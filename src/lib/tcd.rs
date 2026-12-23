//! Tile coder/decoder: drives DWT, quantization, and tier-1/tier-2 per tile.
//!
//! Translated from the OpenJPEG core module `tcd`.

use super::{dwt, event, j2k, mct, openjpeg, opj_includes, p2wave, t1, t2, tgt, thread};
use core::mem::size_of;
use core::ptr;
use std::ptr::NonNull;

// Translation scaffold for OpenJPEG core module `tcd`.

const OPJ_J2K_DEFAULT_NB_SEGS: u32 = 10;
/// Maximum number of resolution levels (C `OPJ_J2K_MAXRLVLS`).
const OPJ_J2K_MAXRLVLS: usize = 33;
const J2K_CCP_CBLKSTY_PTERM: u32 = 0x10;
const OPJ_PROFILE_CINEMA_2K: u16 = 0x0003;
const OPJ_PROFILE_CINEMA_S4K: u16 = 0x0006;
const OPJ_PROFILE_IMF_2K: u16 = 0x0400;
const OPJ_PROFILE_IMF_8K_R: u16 = 0x0900;

/// Errors returned by tile coder encode/decode operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TcdError {
    TileDataSizeMismatch {
        expected: usize,
        actual: usize,
    },
    DecodedTileSizeOverflow,
    DecodedTileDataTooSmall {
        required: u32,
        actual: usize,
    },
    TileDataSizeExceedsSystemLimits,
    InvalidTileWindow,
    MctEncodeFailed,
    MctDecodeFailed,
    DwtEncodeFailed,
    DwtDecodeFailed,
    T1EncodeFailed,
    T1DecodeFailed,
    T2DecodeFailed,
    T2EncodeFailed,
    /// Tile number out of range for the coding parameters.
    InvalidTileNumber,
    /// Component index/count inconsistent with the image.
    InvalidComponent,
    /// A tile-component buffer is missing or smaller than its geometry needs.
    InconsistentTileData,
    /// Allocation of tile data failed.
    OutOfMemory,
}

/// One coding pass emitted for an encoded code-block.
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_pass {
    pub rate: u32,
    pub distortiondec: f64,
    pub len: u32,
    pub term: u32,
}

/// One quality layer entry for an encoded code-block.
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_layer {
    pub numpasses: u32,
    pub len: u32,
    pub disto: f64,
    /// Start of this layer's bytes, as an offset into the owning code-block's
    /// coded data (`opj_tcd_cblk_enc::data`, i.e. `data_storage[1..]`).
    pub data_off: usize,
}

/// Encoder-side code-block state, pass table, and compressed bytes.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_cblk_enc {
    // KEPT: aliases `data_storage[1..]` (leading byte reserved), and the `data`
    // field name collides across several structs, so it is not part of the
    // mechanical `_storage` rewrite; `opj_tcd_layer.data_off` indexes it.
    pub data: *mut u8,
    pub data_storage: Vec<u8>,
    pub layers_storage: Vec<opj_tcd_layer>,
    pub passes_storage: Vec<opj_tcd_pass>,
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub numbps: u32,
    pub numlenbits: u32,
    pub data_size: u32,
    pub numpasses: u32,
    pub numpassesinlayers: u32,
    pub totalpasses: u32,
    /// HT code-blocks (ITU-T T.814): the coded HT sets, indexed like the
    /// Part 1 coding passes (set `j` = passes `3j` (cleanup at bit-plane
    /// `numbps - 1 - j`), `3j + 1` (SigProp), `3j + 2` (MagRef)). Empty for
    /// Part 1 code-blocks.
    pub ht_sets: Vec<HtSetInfo>,
}

/// Coded bytes of one HT set of an encoded HT code-block: the cleanup
/// segment at `cup_off..cup_off + cup_len` of the code-block data, followed
/// directly by the refinement segment (`ref_len` bytes, SigProp + MagRef).
/// `cup_len == 0` marks a set that was not coded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HtSetInfo {
    pub cup_off: u32,
    pub cup_len: u32,
    pub ref_len: u32,
}

/// Layer contribution of an HT code-block whose previous layers hold
/// `prev` coding passes, when the rate allocator asks for `n >= prev`
/// passes: returns the adjusted pass count and the contribution's
/// `(length, offset)` into the code-block data.
///
/// Truncation points of HT code-blocks are an HT cleanup pass alone or a
/// whole HT set (T.814 B.1): a request ending on a SigProp pass is extended
/// by the MagRef pass, which is coded in the same HT refinement segment
/// (and adds no bytes here). A contribution that continues the HT set of the
/// previous layer carries its refinement segment; otherwise it carries the
/// selected set's cleanup (and refinement) segment, and the HT sets it skips
/// are signalled with zero-length segments (B.3 NOTE 2).
pub fn ht_layer_contribution(cblk: &opj_tcd_cblk_enc, prev: u32, n: u32) -> (u32, u32, usize) {
    let mut n = n.min(cblk.totalpasses);
    if n <= prev {
        return (prev, 0, 0);
    }
    if n % 3 == 2 {
        n = (n + 1).min(cblk.totalpasses);
    }
    let j = ((n - 1) / 3) as usize;
    let full = !(n - 1).is_multiple_of(3);
    let Some(set) = cblk.ht_sets.get(j) else {
        return (n, 0, 0);
    };
    if prev > 0 && (prev - 1) / 3 == j as u32 {
        // The previous layer ended on this set's cleanup pass.
        (n, set.ref_len, (set.cup_off + set.cup_len) as usize)
    } else {
        let len = set.cup_len + if full { set.ref_len } else { 0 };
        (n, len, set.cup_off as usize)
    }
}

/// Borrowed chunk of compressed segment data for decoder-side code-block assembly.
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_seg_data_chunk {
    // KEPT: borrows a slice of the incoming compressed codestream; no
    // `_storage` sibling of its own.
    pub data: *mut u8,
    pub len: u32,
}

/// Decoder segment metadata for one code-block contribution.
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_seg {
    pub len: u32,
    pub numpasses: u32,
    pub real_num_passes: u32,
    pub maxpasses: u32,
    pub numnewpasses: u32,
    pub newlen: u32,
}

/// Decoder-side code-block state, segments, chunks, and decoded sample buffer.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_cblk_dec {
    pub segs_storage: Vec<opj_tcd_seg>,
    pub chunks_storage: Vec<opj_tcd_seg_data_chunk>,
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub mb: u32,
    pub numbps: u32,
    pub numlenbits: u32,
    pub numnewpasses: u32,
    pub numsegs: u32,
    pub real_num_segs: u32,
    pub m_current_max_segs: u32,
    pub numchunks: u32,
    pub numchunksalloc: u32,
    // KEPT: managed in t1.rs, where null-vs-non-null is a live decode-path flag
    // (independent of `decoded_data_storage` being populated) and the pointer is
    // consumed cross-module (t1/dwt/ht_dec), so it is not a pure self-alias.
    pub decoded_data: *mut i32,
    pub decoded_data_storage: Vec<i32>,
    pub corrupted: bool,
    /// Code-block of an HT|MIXED tile-component that turned out to be a
    /// Part 1 (EBCOT) code-block (ITU-T T.814 A.4; decided by t2 at its
    /// first non-zero codeword segment length).
    pub mixed_part1: bool,
}

/// Encoder or decoder code-block table owned by a precinct.
#[derive(Clone, Copy, Debug, Default)]
pub enum TcdCblks {
    #[default]
    None,
    Enc(*mut opj_tcd_cblk_enc),
    Dec(*mut opj_tcd_cblk_dec),
}

/// Precinct bounds, code-blocks, and tag trees for inclusion/MSB coding.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_precinct {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub cw: u32,
    pub ch: u32,
    pub cblks: TcdCblks,
    pub cblks_enc_storage: Vec<opj_tcd_cblk_enc>,
    pub cblks_dec_storage: Vec<opj_tcd_cblk_dec>,
    pub block_size: u32,
    pub incltree: Option<Box<tgt::TgtTree>>,
    pub imsbtree: Option<Box<tgt::TgtTree>>,
    /// T.801 QPD / QPC: step size and M_b of the band within this precinct
    /// when they differ from the band's.
    pub p2_quant: Option<(f32, i32)>,
}

/// Subband bounds, quantization step, and precinct table.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_band {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub bandno: u32,
    pub precincts_storage: Vec<opj_tcd_precinct>,
    pub precincts_data_size: u32,
    pub numbps: i32,
    pub stepsize: f32,
    /// Part 2 tile-components: offset of the sub-band in the tile-component
    /// buffer (T.801 Annex F layouts, see `p2wave::leaves`); None for the
    /// Part 1 layout.
    pub p2_buf: Option<(u32, u32)>,
    /// T.801 sub-band geometry for later stages (visual masking): log2
    /// gain, code-block exponents and code-block partition anchor. None
    /// for Part 1 sub-bands without anchor points.
    pub p2_geom: Option<(u32, u32, u32, i32, i32)>,
    /// T.801 Annex L: the tile-component's ROI scaling map (`p2wave::roi_map`).
    pub p2_roi: Option<std::sync::Arc<p2wave::RoiMap>>,
}

/// Resolution level geometry and subband array for one tile component.
#[derive(Clone, Debug)]
pub struct opj_tcd_resolution {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub pw: u32,
    pub ph: u32,
    pub numbands: u32,
    /// At least 3 entries once initialised; Part 2 arbitrary decompositions
    /// (T.801 ADS) may have more.
    pub bands: Vec<opj_tcd_band>,
    pub win_x0: u32,
    pub win_y0: u32,
    pub win_x1: u32,
    pub win_y1: u32,
}

impl Default for opj_tcd_resolution {
    /// Three (Part 1) sub-bands, all empty.
    fn default() -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: 0,
            y1: 0,
            pw: 0,
            ph: 0,
            numbands: 0,
            bands: vec![opj_tcd_band::default(); 3],
            win_x0: 0,
            win_y0: 0,
            win_x1: 0,
            win_y1: 0,
        }
    }
}

/// Tile-component sample buffer and resolution hierarchy.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_tilecomp {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub compno: u32,
    pub numresolutions: u32,
    pub minimum_num_resolutions: u32,
    pub resolutions_storage: Vec<opj_tcd_resolution>,
    pub resolutions_size: u32,
    // KEPT: on the encode path this aliases the source image component's buffer
    // (owns_data == false), not always `data_storage`, so it cannot be replaced
    // by a self-alias to `data_storage`.
    pub data: *mut i32,
    pub data_storage: Vec<i32>,
    pub owns_data: bool,
    pub data_size_needed: usize,
    pub data_size: usize,
    // KEPT: null-vs-non-null is a live flag (whole-tile vs reduced window) read
    // and cleared cross-module (dwt/j2k), so it is not a pure self-alias to
    // `data_win_storage`.
    pub data_win: *mut i32,
    pub data_win_storage: Vec<i32>,
    pub win_x0: u32,
    pub win_y0: u32,
    pub win_x1: u32,
    pub win_y1: u32,
    pub numpix: usize,
}

/// Tile coder representation of one tile and its components.
#[derive(Clone, Debug)]
pub struct opj_tcd_tile {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub numcomps: u32,
    pub comps: Vec<opj_tcd_tilecomp>,
    pub numpix: usize,
    pub distotile: f64,
    pub distolayer: [f64; 100],
    pub packno: u32,
}

impl Default for opj_tcd_tile {
    fn default() -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: 0,
            y1: 0,
            numcomps: 0,
            comps: Vec::new(),
            numpix: 0,
            distotile: 0.0,
            distolayer: [0.0; 100],
            packno: 0,
        }
    }
}

/// Owning heap pointer used for the `*_storage` fields that also have a cached
/// raw-pointer view (`opj_tcd::tcd_image`, `opj_tcd_image::tiles`).
///
/// A `Box` cannot be used there: moving a `Box` or reborrowing it mutably
/// (`as_deref_mut()`) asserts uniqueness, which invalidates every raw pointer
/// previously derived from it (Stacked/Tree Borrows UB on the next raw access,
/// reported by Miri on every encode/decode). `RawOwned` owns the allocation
/// through a plain raw pointer obtained from `Box::leak`; references handed
/// out by `Deref`/`DerefMut` and the cached raw views are all derived from that
/// same pointer, so using one after the other is sound as long as no reference
/// is kept alive across a raw access (the existing access discipline).
pub struct RawOwned<T> {
    ptr: NonNull<T>,
}

impl<T> RawOwned<T> {
    pub fn new(value: T) -> Self {
        // Leaked here, reclaimed with `Box::from_raw` in `drop`.
        Self {
            ptr: NonNull::from(Box::leak(Box::new(value))),
        }
    }

    /// Raw view of the owned value, valid until `self` is dropped.
    pub fn as_ptr(&self) -> *mut T {
        self.ptr.as_ptr()
    }
}

impl<T> core::ops::Deref for RawOwned<T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: `ptr` came from `Box::leak` and is freed only in `drop`.
        unsafe { self.ptr.as_ref() }
    }
}

impl<T> core::ops::DerefMut for RawOwned<T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as in `deref`; `&mut self` gives exclusive access to the owner.
        unsafe { self.ptr.as_mut() }
    }
}

impl<T> Drop for RawOwned<T> {
    fn drop(&mut self) {
        // SAFETY: `ptr` came from `Box::leak` (a `Box` allocation) and is dropped
        // exactly once.
        drop(unsafe { Box::from_raw(self.ptr.as_ptr()) });
    }
}

impl<T: core::fmt::Debug> core::fmt::Debug for RawOwned<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        (**self).fmt(f)
    }
}

/// Tile coder image wrapper holding the active tile array.
#[derive(Debug, Default)]
pub struct opj_tcd_image {
    pub tiles: *mut opj_tcd_tile,
    /// Owned storage backing the transitional raw `tiles` view.
    pub tile_storage: Option<RawOwned<opj_tcd_tile>>,
}

/// Tile coder state connecting image, coding parameters, tile windows, and workers.
#[derive(Debug, Default)]
pub struct opj_tcd {
    pub tp_pos: i32,
    pub tp_num: u32,
    pub cur_tp_num: u32,
    pub cur_totnum_tp: u32,
    pub cur_pino: u32,
    pub tcd_image: *mut opj_tcd_image,
    /// Owned storage backing the transitional raw `tcd_image` view.
    pub tcd_image_storage: Option<RawOwned<opj_tcd_image>>,
    pub image: *mut openjpeg::opj_image,
    pub cp: *mut j2k::opj_cp,
    pub tcp: *mut j2k::opj_tcp,
    pub tcd_tileno: u32,
    pub m_is_decoder: bool,
    pub thread_pool: Option<NonNull<thread::RustThreadPool>>,
    pub win_x0: u32,
    pub win_y0: u32,
    pub win_x1: u32,
    pub win_y1: u32,
    pub whole_tile_decoding: bool,
    pub used_component: Vec<bool>,
    /// Reconstructed image components of the last decoded tile when a Part 2
    /// CBD marker segment defines them (T.801 Annex J); empty otherwise.
    pub part2_out: Vec<crate::part2::P2OutComp>,
    /// Reconstructed tile-components of the last tile decoded by the wide
    /// (64-bit) pipeline (`tcd_wide`), one per image component; empty when
    /// the 32-bit pipeline decoded it.
    pub wide_out: Vec<Option<crate::tcd_wide::WideOutComp>>,
    /// Samples of the tile being encoded by the wide pipeline (one buffer
    /// per component, tile-component area); empty for the 32-bit pipeline.
    pub wide_in: Vec<Vec<i64>>,
}

/// Packet-length marker information collected during tile encoding.
#[derive(Debug, Default)]
pub struct opj_tcd_marker_info {
    pub need_plt: bool,
    pub packet_count: u32,
    pub p_packet_size: Vec<u32>,
}

/// Original C function: `tcd_dump` (openjpeg/src/lib/openjp2/tcd.c:51).
pub fn tcd_dump(tcd: &opj_tcd, img: &openjpeg::opj_image) {
    let _ = (tcd, img);
}

impl opj_tcd {
    /// Original C function: `opj_tcd_create` (openjpeg/src/lib/openjp2/tcd.c:208).
    pub fn create(p_is_decoder: bool) -> Box<opj_tcd> {
        let mut tcd = opj_tcd {
            m_is_decoder: p_is_decoder,
            ..Default::default()
        };
        let storage = RawOwned::new(opj_tcd_image::default());
        tcd.tcd_image = storage.as_ptr();
        tcd.tcd_image_storage = Some(storage);
        Box::new(tcd)
    }

    /// Original C function: `opj_tcd_rateallocate_fixed` (openjpeg/src/lib/openjp2/tcd.c:232).
    pub fn rateallocate_fixed(&mut self) {
        unsafe {
            let mut layno = 0;
            while layno < (*self.tcp).numlayers {
                self.makelayer_fixed(layno, true);
                layno += 1;
            }
        }
    }

    /// Original C function: `opj_tcd_makelayer` (openjpeg/src/lib/openjp2/tcd.c:247).
    ///
    /// Returns whether this layer allocation is unchanged from the previous
    /// threshold attempt; this boolean is not an error status.
    ///
    /// # Invariants
    ///
    /// `tcd` must contain a valid encoded tile hierarchy with code-block layer/pass
    /// storage initialized for `layno`.
    pub fn makelayer(&mut self, layno: u32, thresh: f64, final_: bool) -> bool {
        let layno = layno as usize;
        let tile = self
            .tcd_image_storage
            .as_deref_mut()
            .unwrap()
            .tile_storage
            .as_deref_mut()
            .unwrap();
        let mut layer_allocation_is_same = true;
        // Accumulate the layer distortion in a local so the innermost cblk borrow
        // (deep inside tile.comps) never overlaps the write to tile.distolayer.
        let mut distolayer_acc = 0.0f64;

        let numcomps = tile.numcomps as usize;
        for compno in 0..numcomps {
            let tilec = &mut tile.comps[compno];
            let numresolutions = tilec.numresolutions as usize;
            for resno in 0..numresolutions {
                let res = &mut tilec.resolutions_storage[resno];
                let numbands = res.numbands as usize;
                let nb_precincts = (res.pw * res.ph) as usize;
                for bandno in 0..numbands {
                    if opj_tcd_is_band_empty(&res.bands[bandno]) {
                        continue;
                    }
                    for precno in 0..nb_precincts {
                        let prc = &mut res.bands[bandno].precincts_storage[precno];
                        let nb_cblks = (prc.cw * prc.ch) as usize;
                        if !matches!(prc.cblks, TcdCblks::Enc(_)) {
                            continue;
                        }
                        for cblkno in 0..nb_cblks {
                            let cblk = &mut prc.cblks_enc_storage[cblkno];

                            if layno == 0 {
                                cblk.numpassesinlayers = 0;
                            }
                            let mut n = cblk.numpassesinlayers;

                            if thresh < 0.0 {
                                n = cblk.totalpasses;
                            } else {
                                let mut passno = cblk.numpassesinlayers;
                                while passno < cblk.totalpasses {
                                    let (dr, dd) = if n == 0 {
                                        (
                                            cblk.passes_storage[passno as usize].rate,
                                            cblk.passes_storage[passno as usize].distortiondec,
                                        )
                                    } else {
                                        let prev_rate = cblk.passes_storage[(n - 1) as usize].rate;
                                        let prev_dd =
                                            cblk.passes_storage[(n - 1) as usize].distortiondec;
                                        (
                                            cblk.passes_storage[passno as usize].rate - prev_rate,
                                            cblk.passes_storage[passno as usize].distortiondec
                                                - prev_dd,
                                        )
                                    };

                                    if dr == 0 {
                                        if dd != 0.0 {
                                            n = passno + 1;
                                        }
                                        passno += 1;
                                        continue;
                                    }
                                    if thresh - (dd / dr as f64) < f64::EPSILON {
                                        n = passno + 1;
                                    }
                                    passno += 1;
                                }
                            }

                            let numpassesinlayers = cblk.numpassesinlayers;
                            let ht = if cblk.ht_sets.is_empty() {
                                None
                            } else {
                                let (adj, len, off) =
                                    ht_layer_contribution(cblk, numpassesinlayers, n);
                                n = adj;
                                Some((len, off))
                            };
                            let new_numpasses = n - numpassesinlayers;
                            if cblk.layers_storage[layno].numpasses != new_numpasses {
                                layer_allocation_is_same = false;
                                cblk.layers_storage[layno].numpasses = new_numpasses;
                            }

                            if cblk.layers_storage[layno].numpasses == 0 {
                                cblk.layers_storage[layno].disto = 0.0;
                                continue;
                            }

                            if numpassesinlayers == 0 {
                                let rate = cblk.passes_storage[(n - 1) as usize].rate;
                                let disto = cblk.passes_storage[(n - 1) as usize].distortiondec;
                                let layer = &mut cblk.layers_storage[layno];
                                layer.len = rate;
                                layer.data_off = 0;
                                layer.disto = disto;
                            } else {
                                let rate = cblk.passes_storage[(n - 1) as usize].rate;
                                let disto = cblk.passes_storage[(n - 1) as usize].distortiondec;
                                let prev_rate =
                                    cblk.passes_storage[(numpassesinlayers - 1) as usize].rate;
                                let prev_disto = cblk.passes_storage
                                    [(numpassesinlayers - 1) as usize]
                                    .distortiondec;
                                let layer = &mut cblk.layers_storage[layno];
                                layer.len = rate - prev_rate;
                                layer.data_off = prev_rate as usize;
                                layer.disto = disto - prev_disto;
                            }
                            if let Some((len, off)) = ht {
                                let layer = &mut cblk.layers_storage[layno];
                                layer.len = len;
                                layer.data_off = off;
                            }

                            distolayer_acc += cblk.layers_storage[layno].disto;

                            if final_ {
                                cblk.numpassesinlayers = n;
                            }
                        }
                    }
                }
            }
        }

        tile.distolayer[layno] = distolayer_acc;
        layer_allocation_is_same
    }

    /// Original C function: `opj_tcd_makelayer_fixed` (openjpeg/src/lib/openjp2/tcd.c:355).
    pub fn makelayer_fixed(&mut self, layno: u32, final_: bool) {
        // Copy what we need out of the borrowed cp / tcp / image views, then
        // walk the owned tile tree with bounds-checked indexing.
        // Safety: `self.cp`, `self.tcp` and `self.image` are live views (set by
        // `init` / `encode_tile`) of allocations separate from the tile storage.
        let (numlayers, matrice_src, precs) = unsafe {
            let image = &*self.image;
            (
                (*self.tcp).numlayers,
                // Bounds-checked view of the fixed-allocation matrix
                // (`m_matrice` caches `m_matrice_storage`'s pointer).
                (*self.cp)
                    .m_specific_param
                    .m_enc
                    .m_matrice_storage
                    .as_slice(),
                image
                    .comps_storage
                    .iter()
                    .take(image.numcomps as usize)
                    .map(|c| c.prec)
                    .collect::<Vec<u32>>(),
            )
        };
        // The local table below is [100 layers][33 resolutions][3 bands];
        // j2k enforces these limits, but never index past them.
        if numlayers > 100 || layno >= 100 {
            return;
        }
        let layno_u = layno as usize;
        let tile = self
            .tcd_image_storage
            .as_deref_mut()
            .unwrap()
            .tile_storage
            .as_deref_mut()
            .unwrap();

        let numcomps = (tile.numcomps as usize).min(tile.comps.len());
        let mut matrice = vec![[[0i32; 3]; OPJ_J2K_MAXRLVLS]; 100];
        for compno in 0..numcomps {
            let tilec = &mut tile.comps[compno];
            let Some(&prec) = precs.get(compno) else {
                return;
            };
            let numres = tilec.numresolutions;
            if numres as usize > OPJ_J2K_MAXRLVLS {
                return;
            }

            for i in 0..numlayers {
                for j in 0..numres {
                    for k in 0..3u32 {
                        let idx = (i * numres * 3 + j * 3 + k) as usize;
                        matrice[i as usize][j as usize][k as usize] =
                            ((matrice_src.get(idx).copied().unwrap_or(0) as f32)
                                * ((prec as f32) / 16.0)) as i32;
                    }
                }
            }

            for (resno, res) in tilec
                .resolutions_storage
                .iter_mut()
                .take(numres as usize)
                .enumerate()
            {
                let nb_precincts = res.pw as usize * res.ph as usize;
                for (bandno, band) in res.bands.iter_mut().take(res.numbands as usize).enumerate() {
                    if opj_tcd_is_band_empty(band) {
                        continue;
                    }
                    for prc in band.precincts_storage.iter_mut().take(nb_precincts) {
                        if !matches!(prc.cblks, TcdCblks::Enc(_)) {
                            continue;
                        }
                        let nb_cblks = prc.cw as usize * prc.ch as usize;
                        for cblk in prc.cblks_enc_storage.iter_mut().take(nb_cblks) {
                            // Number of bit-planes equal to zero.
                            let imsb = (prec as i32).wrapping_sub(cblk.numbps as i32);

                            // Correction of the matrix of coefficient to include
                            // the IMSB information.
                            let value = if layno_u == 0 {
                                let v = matrice[0][resno][bandno];
                                if imsb >= v {
                                    0
                                } else {
                                    v - imsb
                                }
                            } else {
                                let prev = matrice[layno_u - 1][resno][bandno];
                                let mut v = matrice[layno_u][resno][bandno].wrapping_sub(prev);
                                if imsb >= prev {
                                    v = v.wrapping_sub(imsb - prev);
                                }
                                // C only clamps in the branch above; a matrix that
                                // decreases from one layer to the next gives a
                                // negative value here, which C turns into a huge
                                // unsigned pass count (out-of-bounds `passes`
                                // reads). No passes is the meaningful result.
                                v.max(0)
                            };

                            if layno_u == 0 {
                                cblk.numpassesinlayers = 0;
                            }
                            let prev_passes = cblk.numpassesinlayers;
                            let value = value as u32;
                            let n = if prev_passes == 0 {
                                if value != 0 {
                                    (3 * value as u64 - 2) as u64
                                } else {
                                    0
                                }
                            } else {
                                3 * value as u64 + prev_passes as u64
                            };
                            // Never include passes the code-block does not have
                            // (C would read stale/zeroed pass records and emit
                            // garbage lengths).
                            let n = n.min(cblk.totalpasses as u64) as u32;
                            let n = n.max(prev_passes);
                            let (n, ht) = if cblk.ht_sets.is_empty() {
                                (n, None)
                            } else {
                                let (adj, len, off) = ht_layer_contribution(cblk, prev_passes, n);
                                (adj, Some((len, off)))
                            };

                            let numpasses = n - prev_passes;
                            let Some(layer) = cblk.layers_storage.get_mut(layno_u) else {
                                continue;
                            };
                            layer.numpasses = numpasses;
                            if numpasses == 0 {
                                continue;
                            }

                            let (Some(pass), Some(prev)) = (
                                cblk.passes_storage.get((n - 1) as usize).copied(),
                                prev_passes.checked_sub(1).map_or(Some(None), |p| {
                                    cblk.passes_storage.get(p as usize).map(|p| Some(*p))
                                }),
                            ) else {
                                continue;
                            };
                            let layer = &mut cblk.layers_storage[layno_u];
                            match prev {
                                None => {
                                    layer.len = pass.rate;
                                    layer.data_off = 0;
                                }
                                Some(prev) => {
                                    layer.len = pass.rate.wrapping_sub(prev.rate);
                                    layer.data_off = prev.rate as usize;
                                }
                            }
                            if let Some((len, off)) = ht {
                                layer.len = len;
                                layer.data_off = off;
                            }

                            if final_ {
                                cblk.numpassesinlayers = n;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Original C function: `opj_tcd_rateallocate` (openjpeg/src/lib/openjp2/tcd.c:465).
    pub fn rateallocate(
        &mut self,
        dest: &mut [u8],
        mut cstr_info: Option<&mut openjpeg::opj_codestream_info>,
        p_manager: &mut dyn event::EventReporter,
    ) {
        // Copy the scalars we need out of the borrowed cp / tcp views up front, so
        // the rate loops can freely re-borrow `self` (for the safe makelayer calls
        // and tile access). Safety: `self.cp` / `self.tcp` are live views for the
        // duration of a self operation.
        let (numlayers, rates, distoratio, alloc_strategy, rsiz) = unsafe {
            let cp = &*self.cp;
            let tcp = &*self.tcp;
            (
                tcp.numlayers,
                tcp.rates,
                tcp.distoratio,
                cp.m_specific_param.m_enc.m_quality_layer_alloc_strategy,
                cp.rsiz,
            )
        };
        let tileno = self.tcd_tileno;
        let (cur_tp_num, tp_pos, cur_pino) = (self.cur_tp_num, self.tp_pos, self.cur_pino);
        // Per-component precision from the borrowed source image.
        let precs: Vec<u32> = unsafe {
            let image = &*self.image;
            (0..image.numcomps as usize)
                .map(|c| image.comps_storage[c].prec)
                .collect()
        };

        let mut min = f64::MAX;
        let mut max = 0.0f64;
        let mut cumdisto = [0.0f64; 100];
        let mut max_se = 0.0f64;

        // Phase 1: gather min/max R-D slope and pixel counts via safe storage
        // navigation of the (owned) tile tree.
        {
            let tile = self
                .tcd_image_storage
                .as_deref_mut()
                .unwrap()
                .tile_storage
                .as_deref_mut()
                .unwrap();
            let mut tile_numpix = 0usize;
            let numcomps = tile.numcomps as usize;
            for compno in 0..numcomps {
                let mut comp_numpix = 0usize;
                {
                    let tilec = &mut tile.comps[compno];
                    for resno in 0..tilec.numresolutions as usize {
                        let res = &mut tilec.resolutions_storage[resno];
                        for bandno in 0..res.numbands as usize {
                            if opj_tcd_is_band_empty(&res.bands[bandno]) {
                                continue;
                            }
                            for precno in 0..(res.pw * res.ph) as usize {
                                let prc = &mut res.bands[bandno].precincts_storage[precno];
                                if !matches!(prc.cblks, TcdCblks::Enc(_)) {
                                    continue;
                                }
                                for cblkno in 0..(prc.cw * prc.ch) as usize {
                                    let cblk = &mut prc.cblks_enc_storage[cblkno];
                                    for passno in 0..cblk.totalpasses as usize {
                                        let (dr, dd) = if passno == 0 {
                                            (
                                                cblk.passes_storage[passno].rate as i32,
                                                cblk.passes_storage[passno].distortiondec,
                                            )
                                        } else {
                                            (
                                                (cblk.passes_storage[passno].rate
                                                    - cblk.passes_storage[passno - 1].rate)
                                                    as i32,
                                                cblk.passes_storage[passno].distortiondec
                                                    - cblk.passes_storage[passno - 1].distortiondec,
                                            )
                                        };
                                        if dr != 0 {
                                            let rdslope = dd / dr as f64;
                                            if rdslope < min {
                                                min = rdslope;
                                            }
                                            if rdslope > max {
                                                max = rdslope;
                                            }
                                        }
                                    }
                                    comp_numpix +=
                                        (cblk.x1 - cblk.x0) as usize * (cblk.y1 - cblk.y0) as usize;
                                }
                            }
                        }
                    }
                    tilec.numpix = comp_numpix;
                }
                tile_numpix += comp_numpix;
                // `2^prec` (identical to C's `(1 << prec)` for every valid
                // precision) without a shift that overflows for prec >= 64 or a
                // panic if the image has fewer components than the tile.
                let prec = precs.get(compno).copied().unwrap_or(0);
                let max_sample = 2.0f64.powi(prec.min(1024) as i32) - 1.0;
                max_se += (max_sample * max_sample) * comp_numpix as f64;
            }
            tile.numpix = tile_numpix;
        }

        let cstr_info_raw: *mut openjpeg::opj_codestream_info = cstr_info
            .as_deref_mut()
            .map_or(ptr::null_mut(), |cstr_info| cstr_info as *mut _);

        // cstr_info.tile is an externally-managed raw array (only touched when the
        // caller requested codestream info — not exercised by the gates).
        if let Some(cstr_info) = cstr_info.as_deref_mut().filter(|c| !c.tile.is_null()) {
            let (numpix, distotile) = {
                let tile = self
                    .tcd_image_storage
                    .as_deref()
                    .unwrap()
                    .tile_storage
                    .as_deref()
                    .unwrap();
                (tile.numpix, tile.distotile)
            };
            unsafe {
                let tile_info = cstr_info.tile.add(tileno as usize);
                (*tile_info).numpix = numpix as i32;
                (*tile_info).distotile = distotile;
                (*tile_info).thresh_storage.resize(numlayers as usize, 0.0);
            }
        }

        for layno in 0..numlayers {
            let mut lo = min;
            let mut hi = max;
            let maxlen = if rates[layno as usize] > 0.0 {
                (rates[layno as usize].ceil() as u32).min(dest.len() as u32)
            } else {
                dest.len() as u32
            };
            let mut stable_thresh = 0.0f64;
            let distotile = self
                .tcd_image_storage
                .as_deref()
                .unwrap()
                .tile_storage
                .as_deref()
                .unwrap()
                .distotile;
            // C source: `distotile - (K * maxSE) / pow(10.0f, distoratio[layno] / 10)`.
            // The reference build (Release, `-ffast-math`) compiles this as
            // `distotile - maxSE * exp(-(double)(distoratio * 0.1f) * ln 10)`
            // (K == 1 folded away); evaluate exactly that so the fixed-quality
            // thresholds, and hence the output, are bit-identical.
            let distotarget = distotile
                - max_se
                    * (-f64::from(distoratio[layno as usize] * 0.1f32) * core::f64::consts::LN_10)
                        .exp();

            let is_rd = alloc_strategy == j2k::QualityLayerAllocationStrategy::RateDistortionRatio;
            let is_fd = alloc_strategy == j2k::QualityLayerAllocationStrategy::FixedDistortionRatio;

            let goodthresh = if (is_rd && rates[layno as usize] > 0.0) || (is_fd && distoratio[layno as usize] > 0.0)
            {
                // t2 borrows the source image / cp pointees (separate allocations
                // from the self struct), so the safe makelayer(self) calls below do
                // not alias it.
                let mut t2 = unsafe { t2::T2::create(&mut *self.image, &mut *self.cp) };
                let mut thresh = 0.0f64;
                let mut last_layer_allocation_ok = false;

                let mut i = 0;
                while i < 128 {
                    let distoachieved;
                    let new_thresh = (lo + hi) / 2.0;
                    if (new_thresh - thresh).abs() <= 0.5 * 1e-5 * thresh {
                        break;
                    }
                    thresh = new_thresh;

                    let layer_allocation_is_same = self.makelayer(layno, thresh, false) && i != 0;

                    // Fresh raw view of the (owned) tile for the still-unsafe t2
                    // encoder; not held across the makelayer call above.
                    let mut encode_failed = |t2: &mut t2::T2, tcd: &mut opj_tcd| -> bool {
                        let tcd_tile = tcd
                            .tcd_image_storage
                            .as_deref_mut()
                            .unwrap()
                            .tile_storage
                            .as_deref_mut()
                            .unwrap() as *mut opj_tcd_tile;
                        unsafe {
                            t2.encode_packets(
                                tileno,
                                &mut *tcd_tile,
                                layno + 1,
                                &mut dest[..maxlen as usize],
                                cstr_info_raw.as_mut(),
                                None,
                                cur_tp_num,
                                tp_pos,
                                cur_pino,
                                t2::T2Mode::ThresholdCalculation,
                                p_manager,
                            )
                            .is_err()
                        }
                    };
                    let distolayer = |tcd: &opj_tcd| -> [f64; 100] {
                        tcd.tcd_image_storage
                            .as_deref()
                            .unwrap()
                            .tile_storage
                            .as_deref()
                            .unwrap()
                            .distolayer
                    };

                    if is_fd {
                        let cinema_imf = (u32::from(rsiz) >= u32::from(OPJ_PROFILE_CINEMA_2K)
                            && u32::from(rsiz) <= u32::from(OPJ_PROFILE_CINEMA_S4K))
                            || (u32::from(rsiz) >= u32::from(OPJ_PROFILE_IMF_2K)
                                && u32::from(rsiz) <= (u32::from(OPJ_PROFILE_IMF_8K_R) | 0x009b));
                        if cinema_imf {
                            if encode_failed(&mut t2, self) {
                                lo = thresh;
                                i += 1;
                                continue;
                            }
                            let dl = distolayer(self);
                            distoachieved = if layno == 0 {
                                dl[0]
                            } else {
                                cumdisto[(layno - 1) as usize] + dl[layno as usize]
                            };
                            if distoachieved < distotarget {
                                hi = thresh;
                                stable_thresh = thresh;
                                i += 1;
                                continue;
                            } else {
                                lo = thresh;
                            }
                        } else {
                            let dl = distolayer(self);
                            distoachieved = if layno == 0 {
                                dl[0]
                            } else {
                                cumdisto[(layno - 1) as usize] + dl[layno as usize]
                            };
                            if distoachieved < distotarget {
                                hi = thresh;
                                stable_thresh = thresh;
                                i += 1;
                                continue;
                            }
                            lo = thresh;
                        }
                    } else if (layer_allocation_is_same && !last_layer_allocation_ok)
                        || (!layer_allocation_is_same && encode_failed(&mut t2, self))
                    {
                        last_layer_allocation_ok = false;
                        lo = thresh;
                        i += 1;
                        continue;
                    } else {
                        last_layer_allocation_ok = true;
                        hi = thresh;
                        stable_thresh = thresh;
                    }
                    i += 1;
                }

                if stable_thresh == 0.0 {
                    thresh
                } else {
                    stable_thresh
                }
            } else {
                -1.0
            };

            if let Some(cstr_info) = cstr_info.as_deref_mut().filter(|c| !c.tile.is_null()) {
                unsafe {
                    let tile_info = cstr_info.tile.add(tileno as usize);
                    let thresh = &mut (*tile_info).thresh_storage;
                    if let Some(t) = thresh.get_mut(layno as usize) {
                        *t = goodthresh;
                    }
                }
            }

            self.makelayer(layno, goodthresh, true);
            let dl = self
                .tcd_image_storage
                .as_deref()
                .unwrap()
                .tile_storage
                .as_deref()
                .unwrap()
                .distolayer;
            cumdisto[layno as usize] = if layno == 0 {
                dl[0]
            } else {
                cumdisto[(layno - 1) as usize] + dl[layno as usize]
            };
        }
    }

    /// Original C function: `opj_tcd_init` (openjpeg/src/lib/openjp2/tcd.c:714).
    pub fn init(
        &mut self,
        p_image: &mut openjpeg::opj_image,
        p_cp: &mut j2k::opj_cp,
        p_tp: Option<&mut thread::RustThreadPool>,
    ) {
        // Stores the borrowed image/cp views and initializes the owned tcd_image
        // via its cached raw `tiles` pointer.
        unsafe {
            self.image = p_image as *mut openjpeg::opj_image;
            self.cp = p_cp as *mut j2k::opj_cp;

            let tile_storage = RawOwned::new(opj_tcd_tile::default());
            (*self.tcd_image).tiles = tile_storage.as_ptr();
            (*self.tcd_image).tile_storage = Some(tile_storage);

            (*(*self.tcd_image).tiles).comps =
                vec![opj_tcd_tilecomp::default(); p_image.numcomps as usize];
            (*(*self.tcd_image).tiles).numcomps = p_image.numcomps;
            self.tp_pos = p_cp.m_specific_param.m_enc.m_tp_pos;
            self.thread_pool = p_tp.map(NonNull::from);
        }
    }
}

/// Reserves room for `len` elements in `v` (fallibly) and grows it to at least
/// `len` default elements. Sizes come from untrusted header values, so an
/// allocation failure must become a decode error rather than an abort.
fn try_grow<T: Clone + Default>(v: &mut Vec<T>, len: usize) -> Result<(), ()> {
    if v.len() < len {
        v.try_reserve_exact(len - v.len()).map_err(|_| ())?;
        v.resize(len, T::default());
    }
    Ok(())
}

/// Allocates a zero-filled `Vec<i32>` of `len` samples, or `None` on failure.
fn try_zeroed_samples(len: usize) -> Option<Vec<i32>> {
    let mut v = Vec::new();
    v.try_reserve_exact(len).ok()?;
    v.resize(len, 0);
    Some(v)
}

/// Original C function: `opj_alloc_tile_component_data` (openjpeg/src/lib/openjp2/tcd.c:760).
///
/// Returns `false` if the allocation failed (as in C).
#[must_use]
pub fn opj_alloc_tile_component_data(l_tilec: &mut opj_tcd_tilecomp) -> bool {
    if l_tilec.data.is_null() || l_tilec.data_size_needed > l_tilec.data_size {
        let sample_count = l_tilec.data_size_needed / size_of::<i32>();
        let Some(storage) = try_zeroed_samples(sample_count) else {
            l_tilec.data_storage = Vec::new();
            l_tilec.data = ptr::null_mut();
            l_tilec.data_size = 0;
            l_tilec.data_size_needed = 0;
            l_tilec.owns_data = false;
            return false;
        };
        l_tilec.data_storage = storage;
        l_tilec.data = if l_tilec.data_storage.is_empty() {
            ptr::null_mut()
        } else {
            l_tilec.data_storage.as_mut_ptr()
        };
        l_tilec.data_size = l_tilec.data_size_needed;
        l_tilec.owns_data = true;
    }
    true
}

impl opj_tcd {
    /// Original C function: `opj_tcd_init_tile` (openjpeg/src/lib/openjp2/tcd.c:791).
    pub fn init_tile(
        &mut self,
        p_tile_no: u32,
        is_encoder: bool,
        sizeof_block: usize,
        manager: &mut dyn event::EventReporter,
    ) -> bool {
        unsafe {
            let l_cp = self.cp;
            // Validate the indices/array sizes the raw-pointer walk below relies
            // on (C trusts j2k for these; a mismatch here would be an OOB access).
            if (*l_cp).tw == 0 || p_tile_no as usize >= (*l_cp).tcps_storage.len() {
                manager.emit(event::EventKind::Error, "Invalid tile number");
                return false;
            }
            let l_tcp = (*l_cp).tcps_storage.as_mut_ptr().add(p_tile_no as usize);
            let l_tile = (*self.tcd_image).tiles;
            let numcomps = (*l_tile).numcomps as usize;
            if (*l_tcp).tccps_storage.len() < numcomps
                || (*l_tile).comps.len() < numcomps
                || (*self.image).comps_storage.len() < numcomps
                || (*self.image).numcomps as usize != numcomps
            {
                manager.emit(event::EventKind::Error, "Inconsistent number of components");
                return false;
            }
            let mut l_tccp = (*l_tcp).tccps_storage.as_mut_ptr();
            let mut l_tilec = (*l_tile).comps.as_mut_ptr();
            let l_image = self.image;
            let mut l_image_comp = (*l_image).comps_storage.as_mut_ptr();
            let p = p_tile_no % (*l_cp).tw;
            let q = p_tile_no / (*l_cp).tw;

            // C relies on "can't be greater than l_image->x1 so won't overflow";
            // check it instead of wrapping/panicking on a bogus SIZ.
            let (Some(l_tx0), Some(l_ty0)) = (
                p.checked_mul((*l_cp).tdx)
                    .and_then(|v| v.checked_add((*l_cp).tx0)),
                q.checked_mul((*l_cp).tdy)
                    .and_then(|v| v.checked_add((*l_cp).ty0)),
            ) else {
                manager.emit(event::EventKind::Error, "Tile coordinates overflow");
                return false;
            };
            (*l_tile).x0 = i64::from(l_tx0.max((*l_image).x0));
            (*l_tile).x1 = i64::from(l_tx0.saturating_add((*l_cp).tdx).min((*l_image).x1));
            if let Some((h, _)) = (*l_cp).p2.tsso {
                // T.801 I-46 / I-48: overlapping tiles.
                let (a, b) = crate::p2wave::tile_axis((*l_cp).tx0, (*l_cp).tdx, p, (*l_image).x0, (*l_image).x1, Some(h));
                ((*l_tile).x0, (*l_tile).x1) = (i64::from(a), i64::from(b));
            }
            if (*l_tile).x0 < 0 || (*l_tile).x1 <= (*l_tile).x0 {
                manager.emit(
                    event::EventKind::Error,
                    "Tile X coordinates are not supported",
                );
                return false;
            }

            (*l_tile).y0 = i64::from(l_ty0.max((*l_image).y0));
            (*l_tile).y1 = i64::from(l_ty0.saturating_add((*l_cp).tdy).min((*l_image).y1));
            if let Some((_, v)) = (*l_cp).p2.tsso {
                // T.801 I-47 / I-49.
                let (a, b) = crate::p2wave::tile_axis((*l_cp).ty0, (*l_cp).tdy, q, (*l_image).y0, (*l_image).y1, Some(v));
                ((*l_tile).y0, (*l_tile).y1) = (i64::from(a), i64::from(b));
            }
            if (*l_tile).y0 < 0 || (*l_tile).y1 <= (*l_tile).y0 {
                manager.emit(
                    event::EventKind::Error,
                    "Tile Y coordinates are not supported",
                );
                return false;
            }

            if (*l_tccp).numresolutions == 0 {
                manager.emit(
                    event::EventKind::Error,
                    "tiles require at least one resolution",
                );
                return false;
            }

            let mut compno = 0;
            while compno < (*l_tile).numcomps {
                // Defensive checks for values j2k is expected to have validated
                // (divisors, shift amounts and the fixed-size per-resolution /
                // per-band tables indexed below).
                {
                    let tccp = &*l_tccp;
                    let numres = tccp.numresolutions as usize;
                    if (*l_image_comp).dx == 0
                        || (*l_image_comp).dy == 0
                        || (*l_image_comp).dx > i32::MAX as u32
                        || (*l_image_comp).dy > i32::MAX as u32
                    {
                        manager.emit(event::EventKind::Error, "Invalid component sub-sampling");
                        return false;
                    }
                    if numres == 0
                        || numres > OPJ_J2K_MAXRLVLS
                        || tccp.prcw_storage.len() < numres
                        || tccp.prch_storage.len() < numres
                        || tccp.stepsizes_storage.len() < 3 * numres - 2
                    {
                        manager.emit(
                            event::EventKind::Error,
                            "Invalid number of resolutions for tile component",
                        );
                        return false;
                    }
                    if tccp.cblkw > 30 || tccp.cblkh > 30 {
                        manager.emit(event::EventKind::Error, "Invalid code-block size");
                        return false;
                    }
                    for resno in 0..numres {
                        let (pdx, pdy) = (tccp.prcw_storage[resno], tccp.prch_storage[resno]);
                        // Precinct exponent 0 is only allowed for the lowest
                        // resolution (Table A.21); larger than 30 would overflow
                        // the i32 shifts below.
                        if pdx > 30 || pdy > 30 || (resno != 0 && (pdx == 0 || pdy == 0)) {
                            manager.emit(event::EventKind::Error, "Invalid precinct size");
                            return false;
                        }
                    }
                    if tccp.numresolutions == (*l_cp).m_specific_param.m_dec.m_reduce {
                        // numresolutions == m_reduce would give
                        // minimum_num_resolutions == 0 (underflow when indexing
                        // `minimum_num_resolutions - 1` later).
                        manager.emit(
                            event::EventKind::Error,
                            "Number of resolutions to remove is not lower than the number of resolutions",
                        );
                        return false;
                    }
                }
                (*l_image_comp).resno_decoded = 0;
                (*l_tilec).x0 = ((*l_tile).x0 + i64::from((*l_image_comp).dx) - 1)
                    / i64::from((*l_image_comp).dx);
                (*l_tilec).y0 = ((*l_tile).y0 + i64::from((*l_image_comp).dy) - 1)
                    / i64::from((*l_image_comp).dy);
                (*l_tilec).x1 = ((*l_tile).x1 + i64::from((*l_image_comp).dx) - 1)
                    / i64::from((*l_image_comp).dx);
                (*l_tilec).y1 = ((*l_tile).y1 + i64::from((*l_image_comp).dy) - 1)
                    / i64::from((*l_image_comp).dy);
                // Tile-component extents beyond 2^31 - 1 samples (a tile
                // wider than half the reference grid) do not fit the DWT's
                // i32 lengths; absolute coordinates can reach 2^32 - 1.
                if (*l_tilec).x1 - (*l_tilec).x0 > i64::from(i32::MAX)
                    || (*l_tilec).y1 - (*l_tilec).y0 > i64::from(i32::MAX)
                {
                    manager.emit(
                        event::EventKind::Error,
                        "Tile-components wider or taller than 2^31 - 1 samples are not supported",
                    );
                    return false;
                }
                (*l_tilec).compno = compno;
                (*l_tilec).numresolutions = (*l_tccp).numresolutions;

                let l_dec = &raw const (*l_cp).m_specific_param.m_dec;
                if (*l_tccp).numresolutions < (*l_dec).m_reduce {
                    (*l_tilec).minimum_num_resolutions = 1;
                } else {
                    (*l_tilec).minimum_num_resolutions =
                        (*l_tccp).numresolutions - (*l_dec).m_reduce;
                }

                if is_encoder {
                    let w = ((*l_tilec).x1 - (*l_tilec).x0) as usize;
                    let h = ((*l_tilec).y1 - (*l_tilec).y0) as usize;
                    if h > 0 && w > usize::MAX / h {
                        manager.emit(
                            event::EventKind::Error,
                            "Size of tile data exceeds system limits",
                        );
                        return false;
                    }
                    let mut l_tile_data_size = w * h;
                    if usize::MAX / size_of::<u32>() < l_tile_data_size {
                        manager.emit(
                            event::EventKind::Error,
                            "Size of tile data exceeds system limits",
                        );
                        return false;
                    }
                    l_tile_data_size *= size_of::<u32>();
                    (*l_tilec).data_size_needed = l_tile_data_size;
                }

                let l_data_size =
                    (*l_tilec).numresolutions * size_of::<opj_tcd_resolution>() as u32;

                (*l_tilec).data_win_storage.clear();
                (*l_tilec).data_win = ptr::null_mut();
                (*l_tilec).win_x0 = 0;
                (*l_tilec).win_y0 = 0;
                (*l_tilec).win_x1 = 0;
                (*l_tilec).win_y1 = 0;

                if (*l_tilec).resolutions_storage.len() < (*l_tilec).numresolutions as usize {
                    (*l_tilec).resolutions_storage.resize(
                        (*l_tilec).numresolutions as usize,
                        opj_tcd_resolution::default(),
                    );
                }
                (*l_tilec).resolutions_size = ((*l_tilec).resolutions_storage.len())
                    .wrapping_mul(size_of::<opj_tcd_resolution>())
                    as u32;

                let mut l_level_no = (*l_tilec).numresolutions;
                let mut l_res = (*l_tilec).resolutions_storage.as_mut_ptr();
                // T.801 Annex F: a DFS changes the resolution / sub-band
                // geometry, an ATK the sub-band gains (the Part 2 inverse
                // transform is normalised as in the standard).
                let l_p2 = (*l_tccp).p2.clone();
                let p2_active = l_p2.is_active();
                // Bounds of stepsizes/prcw/prch (>= 3*numres-2 / numres entries)
                // were validated above.
                let mut l_step_size = (*l_tccp).stepsizes_storage.as_ptr();
                // Index of `l_step_size` (Part 2 decompositions may have more
                // sub-bands than step sizes: checked where it is read).
                let mut l_step_idx = 0usize;

                let mut resno = 0;
                while resno < (*l_tilec).numresolutions {
                    let mut l_x0b;
                    let mut l_y0b;
                    l_level_no -= 1;
                    // Equation F-1 (B-14 for Part 1): per-axis resolution shifts.
                    let (l_xs, l_ys) = p2wave::res_shifts(&l_p2, l_level_no);
                    let (x_scale, y_scale) = (1i64 << l_xs, 1i64 << l_ys);
                    (*l_res).x0 = ((*l_tilec).x0 + x_scale - 1) >> l_xs;
                    (*l_res).y0 = ((*l_tilec).y0 + y_scale - 1) >> l_ys;
                    (*l_res).x1 = ((*l_tilec).x1 + x_scale - 1) >> l_xs;
                    (*l_res).y1 = ((*l_tilec).y1 + y_scale - 1) >> l_ys;

                    let l_pdx = (&(*l_tccp).prcw_storage)[resno as usize];
                    let l_pdy = (&(*l_tccp).prch_storage)[resno as usize];
                    let mut l_tl_prc_x_start = ((*l_res).x0 >> l_pdx) << l_pdx;
                    let mut l_tl_prc_y_start = ((*l_res).y0 >> l_pdy) << l_pdy;
                    // Coordinates are below 2^32 (SIZ), so i64 holds every
                    // intermediate value.
                    let precinct_scale_x = 1i64 << l_pdx;
                    let l_br_prc_x_end = (((*l_res).x1 + precinct_scale_x - 1) >> l_pdx) << l_pdx;
                    let precinct_scale_y = 1i64 << l_pdy;
                    let l_br_prc_y_end = (((*l_res).y1 + precinct_scale_y - 1) >> l_pdy) << l_pdy;

                    let (Ok(l_pw), Ok(l_ph)) = (
                        u32::try_from(if (*l_res).x0 == (*l_res).x1 {
                            0
                        } else {
                            (l_br_prc_x_end - l_tl_prc_x_start) >> l_pdx
                        }),
                        u32::try_from(if (*l_res).y0 == (*l_res).y1 {
                            0
                        } else {
                            (l_br_prc_y_end - l_tl_prc_y_start) >> l_pdy
                        }),
                    ) else {
                        manager.emit(event::EventKind::Error, "Integer overflow");
                        return false;
                    };
                    (*l_res).pw = l_pw;
                    (*l_res).ph = l_ph;
                    // T.801 I.2.1: precinct partition anchored at (zx, zy).
                    let (l_zx, l_zy) = p2wave::cbap((*l_tcp).csty);
                    if l_zx != 0 || l_zy != 0 {
                        let (sx, nx) = p2wave::prc_grid((*l_res).x0, (*l_res).x1, l_pdx, l_zx);
                        let (sy, ny) = p2wave::prc_grid((*l_res).y0, (*l_res).y1, l_pdy, l_zy);
                        let (Ok(nx), Ok(ny)) = (u32::try_from(nx), u32::try_from(ny)) else {
                            manager.emit(event::EventKind::Error, "Integer overflow");
                            return false;
                        };
                        if resno > 0 && (l_pdx == 0 || l_pdy == 0) {
                            manager.emit(
                                event::EventKind::Error,
                                "Code-block anchor points need precinct sizes of at least 2 (T.801 I.2.1)",
                            );
                            return false;
                        }
                        l_tl_prc_x_start = sx;
                        l_tl_prc_y_start = sy;
                        (*l_res).pw = nx;
                        (*l_res).ph = ny;
                    }

                    if (*l_res).pw != 0 && u32::MAX / (*l_res).pw < (*l_res).ph {
                        manager.emit(
                            event::EventKind::Error,
                            "Size of tile data exceeds system limits",
                        );
                        return false;
                    }
                    let l_nb_precincts = (*l_res).pw * (*l_res).ph;
                    if u32::MAX / (size_of::<opj_tcd_precinct>() as u32) < l_nb_precincts {
                        manager.emit(
                            event::EventKind::Error,
                            "Size of tile data exceeds system limits",
                        );
                        return false;
                    }
                    let l_nb_precinct_size = l_nb_precincts * size_of::<opj_tcd_precinct>() as u32;

                    // Splits of the decomposition level whose sub-bands this
                    // resolution adds (T.801 F.1.2): HL/LH/HH, HX or XH.
                    let l_lev = l_level_no + 1;
                    let (l_hsplit, l_vsplit) = if resno == 0 || !p2_active {
                        (true, true)
                    } else {
                        l_p2.split(l_lev)
                    };
                    if !l_hsplit && !l_vsplit {
                        manager.emit(
                            event::EventKind::Error,
                            "Decomposition level without sub-bands",
                        );
                        return false;
                    }
                    let l_band_orients: &[u32] = match (l_hsplit, l_vsplit) {
                        (true, true) => &[1, 2, 3],
                        (true, false) => &[1],
                        _ => &[2],
                    };
                    let (tlcbgxstart, tlcbgystart, cbgwidthexpn, cbgheightexpn) = if resno == 0 {
                        (*l_res).numbands = 1;
                        (l_tl_prc_x_start, l_tl_prc_y_start, l_pdx, l_pdy)
                    } else {
                        (*l_res).numbands = l_band_orients.len() as u32;
                        // Table F.2: a direction that is not split keeps the
                        // precinct size of the resolution.
                        let (gx, ex) = if l_hsplit {
                            ((l_tl_prc_x_start + 1) >> 1, l_pdx - 1)
                        } else {
                            (l_tl_prc_x_start, l_pdx)
                        };
                        let (gy, ey) = if l_vsplit {
                            ((l_tl_prc_y_start + 1) >> 1, l_pdy - 1)
                        } else {
                            (l_tl_prc_y_start, l_pdy)
                        };
                        (gx, gy, ex, ey)
                    };

                    // T.801 F.2.4: the leaf sub-bands of this level (DFS
                    // splits and ADS sub-levels), in packet order.
                    let p2_leaves = if p2_active && resno > 0 {
                        let leaves = p2wave::resolution_leaves(
                            &l_p2,
                            (*l_tilec).numresolutions,
                            resno,
                            ((*l_res).x0, (*l_res).y0, (*l_res).x1, (*l_res).y1),
                        );
                        if leaves.is_empty() {
                            manager.emit(
                                event::EventKind::Error,
                                "Decomposition level without sub-bands",
                            );
                            return false;
                        }
                        (*l_res).numbands = leaves.len() as u32;
                        leaves
                    } else {
                        Vec::new()
                    };
                    let nbands_alloc = ((*l_res).numbands as usize).max(3);
                    if (*l_res).bands.len() < nbands_alloc {
                        (*l_res).bands.resize(nbands_alloc, opj_tcd_band::default());
                    }
                    let cblkwidthexpn = (*l_tccp).cblkw.min(cbgwidthexpn);
                    let cblkheightexpn = (*l_tccp).cblkh.min(cbgheightexpn);
                    let mut l_band = (*l_res).bands.as_mut_ptr();

                    let mut bandno = 0;
                    while bandno < (*l_res).numbands {
                        let p2_leaf = p2_leaves.get(bandno as usize).copied();
                        (*l_band).p2_buf = p2_leaf.map(|leaf| (leaf.bx, leaf.by));
                        // Table F.2: precinct and code-block partitions of a
                        // sub-band `dh` / `dv` splits below its resolution.
                        let (tlcbgxstart, tlcbgystart, cbgwidthexpn, cbgheightexpn, cblkwidthexpn, cblkheightexpn) =
                            match p2_leaf {
                                Some(leaf) => {
                                    if leaf.dh > l_pdx || leaf.dv > l_pdy {
                                        manager.emit(
                                            event::EventKind::Error,
                                            "Precinct size smaller than the sub-level depth of a sub-band",
                                        );
                                        return false;
                                    }
                                    let ceil_shift = |a: i64, d: u32| (a + (1i64 << d) - 1) >> d;
                                    let (ex, ey) = (l_pdx - leaf.dh, l_pdy - leaf.dv);
                                    (
                                        ceil_shift(l_tl_prc_x_start, leaf.dh),
                                        ceil_shift(l_tl_prc_y_start, leaf.dv),
                                        ex,
                                        ey,
                                        (*l_tccp).cblkw.min(ex),
                                        (*l_tccp).cblkh.min(ey),
                                    )
                                }
                                None => (
                                    tlcbgxstart,
                                    tlcbgystart,
                                    cbgwidthexpn,
                                    cbgheightexpn,
                                    cblkwidthexpn,
                                    cblkheightexpn,
                                ),
                            };
                        // T.801 I.2.1 (I-3..I-6) and I.2.2: with code-block
                        // anchor points a precinct starting at `p` of a split
                        // direction starts at (p - z) / 2 + z in a low-pass
                        // and at (p - z) / 2 in a high-pass sub-band (I-3 read
                        // with p relative to the anchor), and code-blocks are
                        // aligned to that precinct partition.
                        let (l_zx, l_zy) = p2wave::cbap((*l_tcp).csty);
                        let (mut tlcbgxstart, mut tlcbgystart) = (tlcbgxstart, tlcbgystart);
                        let mut l_cb_anchor = (0i32, 0i32);
                        if l_zx != 0 || l_zy != 0 {
                            if l_p2.trees.is_some() {
                                manager.emit(
                                    event::EventKind::Error,
                                    "Code-block anchor points with arbitrary decomposition styles (ADS) are not supported",
                                );
                                return false;
                            }
                            let orient = match p2_leaf {
                                Some(leaf) => leaf.orient,
                                None if resno == 0 => 0,
                                None => bandno + 1,
                            };
                            let (sx, sy) = if resno == 0 { (false, false) } else { (l_hsplit, l_vsplit) };
                            let axis = |start: i64, z: i64, split: bool, high: bool| -> (i64, i32) {
                                if !split {
                                    return (start, z as i32);
                                }
                                let a = if high { 0 } else { z as i32 };
                                (((start - z) >> 1) + i64::from(a), a)
                            };
                            let (gx, ax) = axis(l_tl_prc_x_start, l_zx, sx, orient & 1 == 1);
                            let (gy, ay) = axis(l_tl_prc_y_start, l_zy, sy, orient & 2 == 2);
                            tlcbgxstart = gx;
                            tlcbgystart = gy;
                            l_cb_anchor = (ax, ay);
                        }
                        if resno == 0 {
                            (*l_band).bandno = 0;
                            (*l_band).x0 = (*l_res).x0;
                            (*l_band).y0 = (*l_res).y0;
                            (*l_band).x1 = (*l_res).x1;
                            (*l_band).y1 = (*l_res).y1;
                        } else if let Some(leaf) = p2_leaf {
                            // B-15 per split (T.801 F.2.4, Table F.2), the
                            // orientation for the contexts by Table F.1: HX as
                            // HL, XH as LH.
                            (*l_band).bandno = leaf.orient;
                            (*l_band).x0 = leaf.x0;
                            (*l_band).y0 = leaf.y0;
                            (*l_band).x1 = leaf.x1;
                            (*l_band).y1 = leaf.y1;
                        } else {
                            (*l_band).bandno = bandno + 1;
                            l_x0b = ((*l_band).bandno & 1) as i32;
                            l_y0b = ((*l_band).bandno >> 1) as i32;
                            let band_shift = l_level_no + 1;
                            let band_scale = 1i64 << band_shift;
                            (*l_band).x0 = ((*l_tilec).x0 - ((l_x0b as i64) << l_level_no)
                                + band_scale
                                - 1)
                                >> band_shift;
                            (*l_band).y0 = ((*l_tilec).y0 - ((l_y0b as i64) << l_level_no)
                                + band_scale
                                - 1)
                                >> band_shift;
                            (*l_band).x1 = ((*l_tilec).x1 - ((l_x0b as i64) << l_level_no)
                                + band_scale
                                - 1)
                                >> band_shift;
                            (*l_band).y1 = ((*l_tilec).y1 - ((l_y0b as i64) << l_level_no)
                                + band_scale
                                - 1)
                                >> band_shift;
                        }

                        if is_encoder && opj_tcd_is_band_empty(&*l_band) {
                            l_band = l_band.add(1);
                            l_step_size = l_step_size.wrapping_add(1);
                            l_step_idx += 1;
                            bandno += 1;
                            continue;
                        }

                        let log2_gain = if let Some(leaf) = p2_leaf {
                            leaf.log2_gain as i32
                        } else if !is_encoder && (*l_tccp).qmfbid == 0 && !p2_active {
                            0
                        } else if (*l_band).bandno == 0 {
                            0
                        } else if (*l_band).bandno == 3 {
                            2
                        } else {
                            1
                        };
                        (*l_band).p2_geom = (p2_leaf.is_some() || l_cb_anchor != (0, 0)).then(|| {
                            let g = p2_leaf.map_or(log2_gain.max(0) as u32, |l| l.log2_gain);
                            (g, cblkwidthexpn, cblkheightexpn, l_cb_anchor.0, l_cb_anchor.1)
                        });
                        let rb = (*l_image_comp).prec as i32 + log2_gain;
                        // qntsty 1: J2K_CCP_QNTSTY_SIQNT (derived quantization).
                        // Twice the exponent epsilon_b (half-integer with
                        // single-direction levels).
                        let (l_mant, l_expn2) = if p2_active && (*l_tccp).qntsty == 1 {
                            // E-5 with n_b of Table F.2: epsilon_0 - NL + n_b,
                            // n_b = (horizontal + vertical splits) / 2.
                            let s0 = &(&(*l_tccp).stepsizes_storage)[0];
                            let (dh, dv) = match p2_leaf {
                                Some(leaf) => {
                                    let (h, v) = l_p2.depths(l_level_no);
                                    (h + leaf.dh, v + leaf.dv)
                                }
                                None => l_p2.depths(l_level_no),
                            };
                            let nl = (*l_tccp).numresolutions as i32 - 1;
                            (s0.mant, 2 * (s0.expn - nl) + (dh + dv) as i32)
                        } else if p2_active {
                            // More sub-bands than a Part 1 decomposition (ADS):
                            // the step size index is checked.
                            let Some(st) = <[_]>::get(&(*l_tccp).stepsizes_storage, l_step_idx) else {
                                manager.emit(
                                    event::EventKind::Error,
                                    "Fewer quantization step sizes than sub-bands",
                                );
                                return false;
                            };
                            (st.mant, 2 * st.expn)
                        } else {
                            ((*l_step_size).mant, 2 * (*l_step_size).expn)
                        };
                        (*l_band).stepsize = if l_expn2 % 2 == 0 {
                            ((1.0 + l_mant as f64 / 2048.0) * 2.0f64.powi(rb - l_expn2 / 2)) as f32
                        } else {
                            crate::part2::half_exp_stepsize(l_mant, rb, l_expn2)
                        };
                        // E-2 with a half-integer epsilon_b: rounded up, so
                        // that M_b still bounds the magnitude bit-planes.
                        (*l_band).numbps = l_expn2.div_euclid(2) + l_expn2.rem_euclid(2)
                            + (*l_tccp).numgbits as i32
                            - 1;

                        if (*l_band).precincts_storage.len() < l_nb_precincts as usize {
                            if try_grow(&mut (*l_band).precincts_storage, l_nb_precincts as usize)
                                .is_err()
                            {
                                manager.emit(
                                    event::EventKind::Error,
                                    "Not enough memory to handle band precints",
                                );
                                return false;
                            }
                            (*l_band).precincts_data_size = ((*l_band).precincts_storage.len())
                                .wrapping_mul(size_of::<opj_tcd_precinct>())
                                as u32;
                        }
                        // T.801 A.3.11 / A.3.12: the first QPD / QPC entry (in
                        // precedence order) for this resolution and a precinct.
                        let l_qp_list: &[p2wave::Qp] =
                            <[_]>::get(&(*l_tcp).p2.qp_eff, compno as usize).map_or(&[], |v| &v[..]);
                        let mut l_current_precinct = (*l_band).precincts_storage.as_mut_ptr();
                        let mut precno = 0;
                        while precno < l_nb_precincts {
                            (*l_current_precinct).p2_quant = None;
                            if let Some(q) = l_qp_list
                                .iter()
                                .find(|q| u32::from(q.lev) == resno && u32::from(q.prec) == precno)
                            {
                                let (mant, expn2) = if q.qntsty == 1 {
                                    // Derived (E-5) from the signalled NLLL value.
                                    let (e0, m0) = q.steps[0];
                                    let (dh, dv) = match p2_leaf {
                                        Some(leaf) => {
                                            let (h, v) = l_p2.depths(l_level_no);
                                            (h + leaf.dh, v + leaf.dv)
                                        }
                                        None if p2_active => l_p2.depths(l_level_no),
                                        None => {
                                            let n = if resno == 0 { l_level_no } else { l_level_no + 1 };
                                            (n, n)
                                        }
                                    };
                                    let nl = (*l_tccp).numresolutions as i32 - 1;
                                    (m0, 2 * (e0 - nl) + (dh + dv) as i32)
                                } else {
                                    let Some(&(e, m)) = q.steps.get(bandno as usize) else {
                                        manager.emit(
                                            event::EventKind::Error,
                                            "QPD/QPC marker segment with fewer step sizes than sub-bands",
                                        );
                                        return false;
                                    };
                                    (m, 2 * e)
                                };
                                let step = if expn2 % 2 == 0 {
                                    ((1.0 + mant as f64 / 2048.0) * 2.0f64.powi(rb - expn2 / 2)) as f32
                                } else {
                                    crate::part2::half_exp_stepsize(mant, rb, expn2)
                                };
                                let numbps =
                                    expn2.div_euclid(2) + expn2.rem_euclid(2) + i32::from(q.numgbits) - 1;
                                (*l_current_precinct).p2_quant = Some((step, numbps));
                            }
                            let cbgxstart =
                                tlcbgxstart + i64::from(precno % (*l_res).pw) * (1i64 << cbgwidthexpn);
                            let cbgystart =
                                tlcbgystart + i64::from(precno / (*l_res).pw) * (1i64 << cbgheightexpn);
                            let cbgxend = cbgxstart + (1i64 << cbgwidthexpn);
                            let cbgyend = cbgystart + (1i64 << cbgheightexpn);

                            (*l_current_precinct).x0 = cbgxstart.max((*l_band).x0);
                            (*l_current_precinct).y0 = cbgystart.max((*l_band).y0);
                            (*l_current_precinct).x1 = cbgxend.min((*l_band).x1);
                            (*l_current_precinct).y1 = cbgyend.min((*l_band).y1);

                            let (ax, ay) = (i64::from(l_cb_anchor.0), i64::from(l_cb_anchor.1));
                            let tlcblkxstart =
                                (((*l_current_precinct).x0 - ax) >> cblkwidthexpn << cblkwidthexpn) + ax;
                            let tlcblkystart =
                                (((*l_current_precinct).y0 - ay) >> cblkheightexpn << cblkheightexpn) + ay;
                            let cblk_width_scale = 1i64 << cblkwidthexpn;
                            let cblk_height_scale = 1i64 << cblkheightexpn;
                            let brcblkxend =
                                ((((*l_current_precinct).x1 - ax + cblk_width_scale - 1)
                                    >> cblkwidthexpn)
                                    << cblkwidthexpn) + ax;
                            let brcblkyend =
                                ((((*l_current_precinct).y1 - ay + cblk_height_scale - 1)
                                    >> cblkheightexpn)
                                    << cblkheightexpn) + ay;

                            (*l_current_precinct).cw =
                                ((brcblkxend - tlcblkxstart) >> cblkwidthexpn) as u32;
                            (*l_current_precinct).ch =
                                ((brcblkyend - tlcblkystart) >> cblkheightexpn) as u32;
                            let Some(l_nb_code_blocks) = (*l_current_precinct)
                                .cw
                                .checked_mul((*l_current_precinct).ch)
                                .filter(|&n| u32::MAX / (sizeof_block as u32) >= n)
                            else {
                                manager.emit(
                                    event::EventKind::Error,
                                    "Size of code block data exceeds system limits",
                                );
                                return false;
                            };
                            if is_encoder {
                                if (*l_current_precinct).cblks_enc_storage.len()
                                    < l_nb_code_blocks as usize
                                {
                                    if try_grow(
                                        &mut (*l_current_precinct).cblks_enc_storage,
                                        l_nb_code_blocks as usize,
                                    )
                                    .is_err()
                                    {
                                        manager.emit(
                                            event::EventKind::Error,
                                            "Not enough memory for code-blocks",
                                        );
                                        return false;
                                    }
                                    (*l_current_precinct).block_size =
                                        ((*l_current_precinct).cblks_enc_storage.len())
                                            .wrapping_mul(size_of::<opj_tcd_cblk_enc>())
                                            as u32;
                                }
                                (*l_current_precinct).cblks =
                                    if (*l_current_precinct).cblks_enc_storage.is_empty() {
                                        TcdCblks::None
                                    } else {
                                        TcdCblks::Enc(
                                            (*l_current_precinct).cblks_enc_storage.as_mut_ptr(),
                                        )
                                    };
                            } else {
                                if (*l_current_precinct).cblks_dec_storage.len()
                                    < l_nb_code_blocks as usize
                                {
                                    if try_grow(
                                        &mut (*l_current_precinct).cblks_dec_storage,
                                        l_nb_code_blocks as usize,
                                    )
                                    .is_err()
                                    {
                                        manager.emit(
                                            event::EventKind::Error,
                                            "Not enough memory for code-blocks",
                                        );
                                        return false;
                                    }
                                    (*l_current_precinct).block_size =
                                        ((*l_current_precinct).cblks_dec_storage.len())
                                            .wrapping_mul(size_of::<opj_tcd_cblk_dec>())
                                            as u32;
                                }
                                (*l_current_precinct).cblks =
                                    if (*l_current_precinct).cblks_dec_storage.is_empty() {
                                        TcdCblks::None
                                    } else {
                                        TcdCblks::Dec(
                                            (*l_current_precinct).cblks_dec_storage.as_mut_ptr(),
                                        )
                                    };
                            }

                            if (*l_current_precinct).incltree.is_none() {
                                (*l_current_precinct).incltree = tgt::TgtTree::create(
                                    (*l_current_precinct).cw,
                                    (*l_current_precinct).ch,
                                )
                                .ok();
                            } else if (*l_current_precinct)
                                .incltree
                                .as_mut()
                                .unwrap()
                                .init((*l_current_precinct).cw, (*l_current_precinct).ch)
                                .is_err()
                            {
                                (*l_current_precinct).incltree = None;
                            }

                            if (*l_current_precinct).imsbtree.is_none() {
                                (*l_current_precinct).imsbtree = tgt::TgtTree::create(
                                    (*l_current_precinct).cw,
                                    (*l_current_precinct).ch,
                                )
                                .ok();
                            } else if (*l_current_precinct)
                                .imsbtree
                                .as_mut()
                                .unwrap()
                                .init((*l_current_precinct).cw, (*l_current_precinct).ch)
                                .is_err()
                            {
                                (*l_current_precinct).imsbtree = None;
                            }
                            if (*l_current_precinct).incltree.is_none()
                                || (*l_current_precinct).imsbtree.is_none()
                            {
                                manager.emit(
                                    event::EventKind::Error,
                                    "Failed to allocate tag-tree data",
                                );
                                return false;
                            }

                            let mut cblkno = 0;
                            while cblkno < l_nb_code_blocks {
                                let cblkxstart = tlcblkxstart
                                    + i64::from(cblkno % (*l_current_precinct).cw)
                                        * (1i64 << cblkwidthexpn);
                                let cblkystart = tlcblkystart
                                    + i64::from(cblkno / (*l_current_precinct).cw)
                                        * (1i64 << cblkheightexpn);
                                let cblkxend = cblkxstart + (1i64 << cblkwidthexpn);
                                let cblkyend = cblkystart + (1i64 << cblkheightexpn);

                                if is_encoder {
                                    let l_code_block = match (*l_current_precinct).cblks {
                                        TcdCblks::Enc(cblks) => cblks.add(cblkno as usize),
                                        _ => ptr::null_mut(),
                                    };
                                    opj_tcd_code_block_enc_allocate(&mut *l_code_block);
                                    (*l_code_block).x0 = cblkxstart.max((*l_current_precinct).x0);
                                    (*l_code_block).y0 = cblkystart.max((*l_current_precinct).y0);
                                    (*l_code_block).x1 = cblkxend.min((*l_current_precinct).x1);
                                    (*l_code_block).y1 = cblkyend.min((*l_current_precinct).y1);
                                    opj_tcd_code_block_enc_allocate_data(&mut *l_code_block);
                                } else {
                                    let l_code_block = match (*l_current_precinct).cblks {
                                        TcdCblks::Dec(cblks) => cblks.add(cblkno as usize),
                                        _ => ptr::null_mut(),
                                    };
                                    opj_tcd_code_block_dec_allocate(&mut *l_code_block);
                                    (*l_code_block).x0 = cblkxstart.max((*l_current_precinct).x0);
                                    (*l_code_block).y0 = cblkystart.max((*l_current_precinct).y0);
                                    (*l_code_block).x1 = cblkxend.min((*l_current_precinct).x1);
                                    (*l_code_block).y1 = cblkyend.min((*l_current_precinct).y1);
                                    // t1 converts the extents to u32 and writes the
                                    // block into the band area; an inverted block
                                    // (only possible from a degenerate precinct)
                                    // must never reach it.
                                    if (*l_code_block).x1 < (*l_code_block).x0
                                        || (*l_code_block).y1 < (*l_code_block).y0
                                    {
                                        manager.emit(
                                            event::EventKind::Error,
                                            "Invalid code-block coordinates",
                                        );
                                        return false;
                                    }
                                }
                                cblkno += 1;
                            }

                            l_current_precinct = l_current_precinct.add(1);
                            precno += 1;
                        }

                        l_band = l_band.add(1);
                        l_step_size = l_step_size.wrapping_add(1);
                        l_step_idx += 1;
                        bandno += 1;
                    }

                    l_res = l_res.add(1);
                    resno += 1;
                }

                // T.801 Annex L: the ROI scaling map of the tile-component,
                // shared by its sub-bands (used by t1).
                let l_roi = if !(*l_tccp).p2.rois.is_empty() {
                    match p2wave::roi_map(
                        &*l_tilec,
                        &(*l_tccp).p2,
                        (*l_tccp).qmfbid == 1,
                        &(*l_tccp).p2.rois,
                        (*l_image_comp).dx,
                        (*l_image_comp).dy,
                    ) {
                        Ok(m) => Some(std::sync::Arc::new(m)),
                        Err(_) => {
                            manager.emit(event::EventKind::Error, "Cannot build the region of interest mask");
                            return false;
                        }
                    }
                } else {
                    None
                };
                let l_res_all = &mut (*l_tilec).resolutions_storage;
                for res in l_res_all.iter_mut() {
                    for band in res.bands.iter_mut() {
                        band.p2_roi = l_roi.clone();
                    }
                }

                l_tccp = l_tccp.add(1);
                l_tilec = l_tilec.add(1);
                l_image_comp = l_image_comp.add(1);
                compno += 1;
            }

            true
        }
    }

    /// Original C function: `opj_tcd_init_encode_tile` (openjpeg/src/lib/openjp2/tcd.c:1266).
    pub fn init_encode_tile(
        &mut self,
        p_tile_no: u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        self.init_tile(p_tile_no, true, size_of::<opj_tcd_cblk_enc>(), p_manager)
    }

    /// Original C function: `opj_tcd_init_decode_tile` (openjpeg/src/lib/openjp2/tcd.c:1273).
    pub fn init_decode_tile(
        &mut self,
        p_tile_no: u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        self.init_tile(p_tile_no, false, size_of::<opj_tcd_cblk_dec>(), p_manager)
    }
}

/// Original C function: `opj_tcd_code_block_enc_allocate` (openjpeg/src/lib/openjp2/tcd.c:1283).
pub fn opj_tcd_code_block_enc_allocate(p_code_block: &mut opj_tcd_cblk_enc) {
    if p_code_block.layers_storage.is_empty() {
        p_code_block.layers_storage = vec![opj_tcd_layer::default(); 100];
    }
    if p_code_block.passes_storage.is_empty() {
        p_code_block.passes_storage = vec![opj_tcd_pass::default(); 100];
    }
}

/// Original C function: `opj_tcd_code_block_enc_allocate_data` (openjpeg/src/lib/openjp2/tcd.c:1307).
///
/// Invariant relied upon by t1/mqc: `data == data_storage.as_mut_ptr() + 1`
/// with `data_size + 1 == data_storage.len()` (byte 0 is the fake byte that
/// `opj_mqc_init_enc` addresses as `data - 1`).
pub fn opj_tcd_code_block_enc_allocate_data(p_code_block: &mut opj_tcd_cblk_enc) {
    // Code-block extents are at most 1024x1024 (cblkw/cblkh validated), so
    // this cannot overflow; clamp negative extents to 0 instead of wrapping.
    let w = p_code_block.x1.saturating_sub(p_code_block.x0).max(0) as u32;
    let h = p_code_block.y1.saturating_sub(p_code_block.y0).max(0) as u32;
    let l_data_size = w
        .saturating_mul(h)
        .saturating_mul(size_of::<u32>() as u32)
        .saturating_add(74);

    // Also re-establish the pointer invariant if it was broken (e.g. a
    // cloned code-block whose `data` still points into the original).
    let invariant_ok = p_code_block.data_storage.len() == p_code_block.data_size as usize + 1
        && p_code_block.data == p_code_block.data_storage.as_mut_ptr().wrapping_add(1);
    if l_data_size > p_code_block.data_size || !invariant_ok {
        p_code_block.data_storage = vec![0; l_data_size as usize + 1];
        p_code_block.data_size = l_data_size;
        p_code_block.data = unsafe { p_code_block.data_storage.as_mut_ptr().add(1) };
    }
}

/// Original C function: `opj_tcd_reinit_segment` (openjpeg/src/lib/openjp2/tcd.c:1348).
pub fn opj_tcd_reinit_segment(seg: &mut opj_tcd_seg) {
    *seg = opj_tcd_seg::default();
}

/// Original C function: `opj_tcd_code_block_dec_allocate` (openjpeg/src/lib/openjp2/tcd.c:1356).
pub fn opj_tcd_code_block_dec_allocate(p_code_block: &mut opj_tcd_cblk_dec) {
    if p_code_block.segs_storage.is_empty() {
        p_code_block.segs_storage = vec![opj_tcd_seg::default(); OPJ_J2K_DEFAULT_NB_SEGS as usize];
        p_code_block.m_current_max_segs = OPJ_J2K_DEFAULT_NB_SEGS;
    } else {
        let l_segs_storage = core::mem::take(&mut p_code_block.segs_storage);
        let l_current_max_segs = p_code_block.m_current_max_segs;
        let l_chunks_storage = core::mem::take(&mut p_code_block.chunks_storage);
        let l_numchunksalloc = p_code_block.numchunksalloc;

        *p_code_block = opj_tcd_cblk_dec::default();
        p_code_block.segs_storage = l_segs_storage;
        p_code_block.m_current_max_segs = l_current_max_segs;
        for seg in p_code_block
            .segs_storage
            .iter_mut()
            .take(l_current_max_segs as usize)
        {
            opj_tcd_reinit_segment(seg);
        }
        p_code_block.chunks_storage = l_chunks_storage;
        p_code_block.numchunksalloc = l_numchunksalloc;
    }
}

impl opj_tcd {
    /// Original C function: `opj_tcd_get_decoded_tile_size` (openjpeg/src/lib/openjp2/tcd.c:1394).
    ///
    /// # Invariants
    ///
    /// `p_tcd.image`, `p_tcd.tcd_image`, `(*p_tcd.tcd_image).tiles`, the image
    /// component buffer, and each referenced tile-component resolution buffer must
    /// be valid for the component/resolution counts stored in the codec state.
    pub fn get_decoded_tile_size(
        &self,
        take_into_account_partial_decoding: bool,
    ) -> Result<u32, TcdError> {
        let mut l_data_size = 0u32;
        // Safety: self.image is a borrowed view of the caller's live image, set at
        // tile init; it outlives this shared-borrow call. This is the one genuinely
        // borrowed pointer (no storage sibling); everything else indexes storage.
        let image = unsafe { &*self.image };
        let tile = self
            .tcd_image_storage
            .as_ref()
            .unwrap()
            .tile_storage
            .as_ref()
            .unwrap();
        let image_components = image
            .comps_storage
            .get(..image.numcomps as usize)
            .ok_or(TcdError::InvalidComponent)?;

        for (l_img_comp, l_tile_comp) in image_components.iter().zip(tile.comps.iter()) {
            let mut l_size_comp = l_img_comp.prec >> 3;
            let l_remaining = l_img_comp.prec & 7;

            if l_remaining != 0 {
                l_size_comp += 1;
            }

            if l_size_comp == 3 {
                l_size_comp = 4;
            }

            let l_res = l_tile_comp
                .minimum_num_resolutions
                .checked_sub(1)
                .and_then(|r| l_tile_comp.resolutions_storage.get(r as usize))
                .ok_or(TcdError::InconsistentTileData)?;
            let (w, h) = if take_into_account_partial_decoding && !self.whole_tile_decoding {
                (
                    l_res.win_x1.saturating_sub(l_res.win_x0),
                    l_res.win_y1.saturating_sub(l_res.win_y0),
                )
            } else {
                (
                    l_res.x1.saturating_sub(l_res.x0).max(0) as u32,
                    l_res.y1.saturating_sub(l_res.y0).max(0) as u32,
                )
            };

            let l_temp = w
                .checked_mul(h)
                .and_then(|area| area.checked_mul(l_size_comp))
                .ok_or(TcdError::DecodedTileSizeOverflow)?;
            l_data_size = l_data_size
                .checked_add(l_temp)
                .ok_or(TcdError::DecodedTileSizeOverflow)?;
        }

        Ok(l_data_size)
    }

    /// Original C function: `opj_tcd_encode_tile` (openjpeg/src/lib/openjp2/tcd.c:1449).
    pub fn encode_tile(
        &mut self,
        p_tile_no: u32,
        p_dest: &mut [u8],
        mut p_cstr_info: Option<&mut openjpeg::opj_codestream_info>,
        p_marker_info: Option<&mut opj_tcd_marker_info>,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, TcdError> {
        // Borrowed self.cp deref + the still-unsafe dc-shift/mct/t2 encode entry
        // points stay in this localized block.
        unsafe {
            if self.cur_tp_num == 0 {
                if p_tile_no as usize >= (*self.cp).tcps_storage.len() {
                    return Err(TcdError::InvalidTileNumber);
                }
                self.tcd_tileno = p_tile_no;
                self.tcp = (*self.cp).tcps_storage.as_mut_ptr().add(p_tile_no as usize);

                if !self.wide_in.is_empty() {
                    // Components beyond the 32-bit pipeline (`tcd_wide`).
                    self.encode_tile_wide_t1()?;
                } else {
                    if self.dc_level_shift_encode().is_err() {
                        return Err(TcdError::MctEncodeFailed);
                    }
                    if self.mct_encode().is_err() {
                        return Err(TcdError::MctEncodeFailed);
                    }
                    if self.dwt_encode().is_err() {
                        return Err(TcdError::DwtEncodeFailed);
                    }
                    // T.801 Annex E: visual masking after the forward DWT.
                    if crate::part2::vms_active((*self.cp).rsiz, (*self.tcp).p2c.as_deref()) {
                        self.part2_visual_masking(true)?;
                    }
                    if self.t1_encode().is_err() {
                        return Err(TcdError::T1EncodeFailed);
                    }
                }
                self.rate_allocate_encode(p_dest, p_cstr_info.as_deref_mut(), p_manager);
            }

            if let Some(cstr_info) = p_cstr_info.as_deref_mut() {
                cstr_info.index_write = 1;
            }

            self.t2_encode(p_dest, p_cstr_info, p_marker_info, p_manager)
        }
    }

    /// Original C function: `opj_tcd_decode_tile` (openjpeg/src/lib/openjp2/tcd.c:1545).
    pub fn decode_tile(
        &mut self,
        win_x0: u32,
        win_y0: u32,
        win_x1: u32,
        win_y1: u32,
        numcomps_to_decode: u32,
        comps_indices: &[u32],
        p_src: &[u8],
        p_tile_no: u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<(), TcdError> {
        // Borrowed self.image / self.cp / self.tcd_image are live views for the
        // duration of a tcd operation; the still-unsafe t2/t1 decode entry points
        // are called below within this block.
        unsafe {
            if p_tile_no as usize >= (*self.cp).tcps_storage.len() {
                return Err(TcdError::InvalidTileNumber);
            }
            let numcomps = (*self.image).numcomps as usize;
            {
                let tile = &*(*self.tcd_image).tiles;
                if tile.comps.len() < numcomps
                    || (*self.image).comps_storage.len() < numcomps
                    || (*(*self.cp).tcps_storage.as_ptr().add(p_tile_no as usize))
                        .tccps_storage
                        .len()
                        < numcomps
                {
                    return Err(TcdError::InvalidComponent);
                }
            }
            if numcomps_to_decode as usize > comps_indices.len()
                || comps_indices[..numcomps_to_decode as usize]
                    .iter()
                    .any(|&c| c as usize >= numcomps)
            {
                p_manager.emit(event::EventKind::Error, "Invalid component index");
                return Err(TcdError::InvalidComponent);
            }
            self.tcd_tileno = p_tile_no;
            self.tcp = (*self.cp).tcps_storage.as_mut_ptr().add(p_tile_no as usize);
            self.win_x0 = win_x0;
            self.win_y0 = win_y0;
            self.win_x1 = win_x1;
            self.win_y1 = win_y1;
            // Visual masking (T.801 E.3) runs over whole sub-bands: decode
            // the whole tile, the output keeps the requested window.
            if crate::part2::vms_active((*self.cp).rsiz, (*self.tcp).p2c.as_deref()) {
                let t = &*(*self.tcd_image).tiles;
                self.win_x0 = t.x0 as u32;
                self.win_y0 = t.y0 as u32;
                self.win_x1 = t.x1 as u32;
                self.win_y1 = t.y1 as u32;
            }
            self.whole_tile_decoding = true;

            self.used_component.clear();

            if numcomps_to_decode != 0 {
                self.used_component = vec![false; (*self.image).numcomps as usize];
                let mut compno = 0;
                while compno < numcomps_to_decode {
                    self.used_component[comps_indices[compno as usize] as usize] = true;
                    compno += 1;
                }
            }

            let tile = &*(*self.tcd_image).tiles;
            let image = &*self.image;
            let image_components = &image.comps_storage[..image.numcomps as usize];

            // Part 2 decompositions / kernels are reconstructed for the whole
            // tile-component (a window is cut from the result), so a tile
            // with one is decoded whole.
            let any_p2 = (&(*self.tcp).tccps_storage)[..(*self.image).numcomps as usize]
                .iter()
                .enumerate()
                .any(|(c, tccp)| {
                    tccp.p2.is_active()
                        && (self.used_component.is_empty() || self.used_component[c])
                });
            let mut compno = 0;
            while compno < (*self.image).numcomps {
                if !self.used_component.is_empty() && !self.used_component[compno as usize] {
                    compno += 1;
                    continue;
                }
                if any_p2 {
                    break;
                }
                if !opj_tcd_is_whole_tilecomp_decoding(
                    &tile.comps[compno as usize],
                    &image_components[compno as usize],
                    self.win_x0,
                    self.win_y0,
                    self.win_x1,
                    self.win_y1,
                ) {
                    self.whole_tile_decoding = false;
                    break;
                }
                compno += 1;
            }

            if self.whole_tile_decoding {
                compno = 0;
                while compno < (*self.image).numcomps {
                    let tilec = (*(*self.tcd_image).tiles)
                        .comps
                        .as_mut_ptr()
                        .add(compno as usize);
                    if !self.used_component.is_empty() && !self.used_component[compno as usize] {
                        compno += 1;
                        continue;
                    }
                    let tilec_ref = &*tilec;
                    let Some(l_res) = tilec_ref
                        .minimum_num_resolutions
                        .checked_sub(1)
                        .and_then(|r| tilec_ref.resolutions_storage.get(r as usize))
                    else {
                        return Err(TcdError::InconsistentTileData);
                    };
                    let res_w = (l_res.x1 - l_res.x0) as usize;
                    let res_h = (l_res.y1 - l_res.y0) as usize;
                    if res_h > 0 && res_w > usize::MAX / res_h {
                        p_manager.emit(
                            event::EventKind::Error,
                            "Size of tile data exceeds system limits",
                        );
                        return Err(TcdError::TileDataSizeExceedsSystemLimits);
                    }
                    let mut l_data_size = res_w * res_h;
                    if l_data_size > usize::MAX / size_of::<u32>() {
                        p_manager.emit(
                            event::EventKind::Error,
                            "Size of tile data exceeds system limits",
                        );
                        return Err(TcdError::TileDataSizeExceedsSystemLimits);
                    }
                    l_data_size *= size_of::<u32>();
                    (*tilec).data_size_needed = l_data_size;
                    if !opj_alloc_tile_component_data(&mut *tilec) {
                        p_manager.emit(
                            event::EventKind::Error,
                            "Size of tile data exceeds system limits",
                        );
                        return Err(TcdError::OutOfMemory);
                    }
                    compno += 1;
                }
            } else {
                compno = 0;
                while compno < (*self.image).numcomps {
                    let tilec = (*(*self.tcd_image).tiles)
                        .comps
                        .as_mut_ptr()
                        .add(compno as usize);
                    let image_comp = (*self.image).comps_storage.as_ptr().add(compno as usize);
                    if !self.used_component.is_empty() && !self.used_component[compno as usize] {
                        compno += 1;
                        continue;
                    }

                    (*tilec).win_x0 =
                        ((*tilec).x0 as u32).max(self.win_x0.div_ceil((*image_comp).dx));
                    (*tilec).win_y0 =
                        ((*tilec).y0 as u32).max(self.win_y0.div_ceil((*image_comp).dy));
                    (*tilec).win_x1 =
                        ((*tilec).x1 as u32).min(self.win_x1.div_ceil((*image_comp).dx));
                    (*tilec).win_y1 =
                        ((*tilec).y1 as u32).min(self.win_y1.div_ceil((*image_comp).dy));
                    if (*tilec).win_x1 < (*tilec).win_x0 || (*tilec).win_y1 < (*tilec).win_y0 {
                        p_manager.emit(event::EventKind::Error, "Invalid tilec->win_xxx values");
                        return Err(TcdError::InvalidTileWindow);
                    }

                    let mut resno = 0;
                    while resno < (*tilec).numresolutions {
                        let res = (*tilec)
                            .resolutions_storage
                            .as_mut_ptr()
                            .add(resno as usize);
                        let shift = (*tilec).numresolutions - 1 - resno;
                        let scale = 1u64 << shift;
                        (*res).win_x0 = u64::from((*tilec).win_x0).div_ceil(scale) as u32;
                        (*res).win_y0 = u64::from((*tilec).win_y0).div_ceil(scale) as u32;
                        (*res).win_x1 = u64::from((*tilec).win_x1).div_ceil(scale) as u32;
                        (*res).win_y1 = u64::from((*tilec).win_y1).div_ceil(scale) as u32;
                        resno += 1;
                    }
                    compno += 1;
                }
            }

            // Surface self's borrowed image/cp views as typed refs for t2_decode.
            // They point at separate caller-owned allocations (not into self), so
            // holding them alongside &mut self is sound.
            let p_image = &mut *self.image;
            let p_cp = &mut *self.cp;
            if self
                .t2_decode(p_image, p_cp, p_src, &mut *p_manager)
                .is_err()
            {
                return Err(TcdError::T2DecodeFailed);
            }
            // Samples or coefficients beyond 31 bits: 64-bit pipeline.
            self.wide_out.clear();
            if self.wide_tile_needed() {
                return self.decode_tile_wide(&mut *p_manager);
            }
            if self.t1_decode(&mut *p_manager).is_err() {
                return Err(TcdError::T1DecodeFailed);
            }

            if !self.whole_tile_decoding {
                compno = 0;
                while compno < (*self.image).numcomps {
                    let tilec = (*(*self.tcd_image).tiles)
                        .comps
                        .as_mut_ptr()
                        .add(compno as usize);
                    let image_comp = (*self.image).comps_storage.as_ptr().add(compno as usize);

                    (*tilec).data_win_storage.clear();
                    (*tilec).data_win = ptr::null_mut();

                    if !self.used_component.is_empty() && !self.used_component[compno as usize] {
                        compno += 1;
                        continue;
                    }
                    let tilec_ref = &*tilec;
                    let Some(res) = tilec_ref
                        .resolutions_storage
                        .get((*image_comp).resno_decoded as usize)
                    else {
                        return Err(TcdError::InconsistentTileData);
                    };
                    let w = res.win_x1.saturating_sub(res.win_x0) as usize;
                    let h = res.win_y1.saturating_sub(res.win_y0) as usize;
                    if w > 0 && h > 0 {
                        if w > usize::MAX / h {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Size of tile data exceeds system limits",
                            );
                            return Err(TcdError::TileDataSizeExceedsSystemLimits);
                        }
                        let l_data_size = w * h;
                        if l_data_size > usize::MAX / size_of::<i32>() {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Size of tile data exceeds system limits",
                            );
                            return Err(TcdError::TileDataSizeExceedsSystemLimits);
                        }
                        let Some(storage) = try_zeroed_samples(l_data_size) else {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Size of tile data exceeds system limits",
                            );
                            return Err(TcdError::OutOfMemory);
                        };
                        (*tilec).data_win_storage = storage;
                        (*tilec).data_win = (*tilec).data_win_storage.as_mut_ptr();
                    }
                    compno += 1;
                }
            }

            // T.801 Annex E: masking compensation before the inverse DWT.
            if crate::part2::vms_active((*self.cp).rsiz, (*self.tcp).p2c.as_deref()) {
                self.part2_visual_masking(false)?;
            }
            if self.dwt_decode().is_err() {
                return Err(TcdError::DwtDecodeFailed);
            }
            // T.801 component extensions (MCT/CBD, DCO, NLT) replace the
            // Part 1 component transform and DC level shift.
            let p2_mode = crate::part2::tile_mode((*self.cp).rsiz, (*self.tcp).p2c.as_deref());
            self.part2_out.clear();
            if p2_mode != crate::part2::TileMode::Part1 {
                return self.part2_component_decode(p2_mode, p_manager);
            }
            if !self.mct_decode(p_manager) {
                return Err(TcdError::MctDecodeFailed);
            }
            self.dc_level_shift_decode()?;

            Ok(())
        }
    }

    /// Original C function: `opj_tcd_update_tile_data` (openjpeg/src/lib/openjp2/tcd.c:1799).
    ///
    /// # Invariants
    ///
    /// `p_tcd` must contain valid image/TCD tile pointers, valid image component
    /// storage, and each referenced tile-component data/data-window buffer must be
    /// readable for the decoded tile geometry.
    pub fn update_tile_data(&self, p_dest: &mut [u8]) -> Result<(), TcdError> {
        let l_data_size = self.get_decoded_tile_size(true)?;
        if l_data_size as usize > p_dest.len() {
            return Err(TcdError::DecodedTileDataTooSmall {
                required: l_data_size,
                actual: p_dest.len(),
            });
        }

        // Safety: self.image is the one borrowed pointer with no storage sibling; it is
        // a live view of the caller's image for the duration of this shared-borrow call.
        let image = unsafe { &*self.image };
        let tile = self
            .tcd_image_storage
            .as_ref()
            .unwrap()
            .tile_storage
            .as_ref()
            .unwrap();
        let image_components = image
            .comps_storage
            .get(..image.numcomps as usize)
            .ok_or(TcdError::InvalidComponent)?;
        let whole = self.whole_tile_decoding;
        let mut dest_offset = 0usize;

        for (l_img_comp, l_tilec) in image_components.iter().zip(tile.comps.iter()) {
            let mut l_size_comp = l_img_comp.prec >> 3;
            let l_remaining = l_img_comp.prec & 7;
            // On decode `data`/`data_win` are the cached ptrs of the *_storage siblings.
            let (l_width, l_height, l_stride, use_win) =
                tilecomp_output_geometry(l_tilec, l_img_comp.resno_decoded, whole)
                    .ok_or(TcdError::InconsistentTileData)?;
            let src: &[i32] = if use_win {
                &l_tilec.data_win_storage
            } else {
                &l_tilec.data_storage
            };

            if l_remaining != 0 {
                l_size_comp += 1;
            }
            if l_size_comp == 3 {
                l_size_comp = 4;
            }
            let bytes_per_sample = match l_size_comp {
                1 => 1usize,
                2 => 2,
                _ => 4,
            };

            // Bounds-check source and destination once per component so the
            // copy loop below cannot index out of range. (The destination size
            // check above uses minimum_num_resolutions, which may differ from
            // resno_decoded.)
            let nb_samples = l_width as usize * l_height as usize;
            let required = required_samples(l_width, l_height, l_stride);
            if required > src.len() {
                return Err(TcdError::InconsistentTileData);
            }
            if nb_samples
                .checked_mul(bytes_per_sample)
                .and_then(|n| n.checked_add(dest_offset))
                .is_none_or(|end| end > p_dest.len())
            {
                return Err(TcdError::DecodedTileDataTooSmall {
                    required: l_data_size,
                    actual: p_dest.len(),
                });
            }

            let mut idx = 0usize;
            for _ in 0..l_height {
                for _ in 0..l_width {
                    let v = src[idx];
                    match l_size_comp {
                        1 => {
                            p_dest[dest_offset] = (if l_img_comp.sgnd != 0 {
                                v as i8
                            } else {
                                (v & 0xff) as i8
                            }) as u8;
                            dest_offset += 1;
                        }
                        2 => {
                            let bytes = if l_img_comp.sgnd != 0 {
                                (v as i16).to_ne_bytes()
                            } else {
                                ((v & 0xffff) as i16).to_ne_bytes()
                            };
                            p_dest[dest_offset..dest_offset + size_of::<i16>()]
                                .copy_from_slice(&bytes);
                            dest_offset += size_of::<i16>();
                        }
                        _ => {
                            p_dest[dest_offset..dest_offset + size_of::<i32>()]
                                .copy_from_slice(&v.to_ne_bytes());
                            dest_offset += size_of::<i32>();
                        }
                    }
                    idx += 1;
                }
                idx += l_stride as usize;
            }
        }

        Ok(())
    }

    /// Original C function: `opj_tcd_t2_decode` (openjpeg/src/lib/openjp2/tcd.c:2009).
    pub fn t2_decode(
        &mut self,
        p_image: &mut openjpeg::opj_image,
        p_cp: &mut j2k::opj_cp,
        p_src_data: &[u8],
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, TcdError> {
        let tileno = self.tcd_tileno;
        let (wx0, wy0, wx1, wy1) = (self.win_x0, self.win_y0, self.win_x1, self.win_y1);
        let tile = self
            .tcd_image_storage
            .as_mut()
            .unwrap()
            .tile_storage
            .as_mut()
            .unwrap();
        // image / cp are now passed as typed references (P4: no raw self.image /
        // self.cp deref here); opj_t2_create ties them to the returned T2.
        let mut l_t2 = t2::T2::create(p_image, p_cp);

        l_t2.decode_packets(tileno, tile, wx0, wy0, wx1, wy1, p_src_data, p_manager)
            .map_err(|_| TcdError::T2DecodeFailed)
    }

    /// Original C function: `opj_tcd_t1_decode` (openjpeg/src/lib/openjp2/tcd.c:2044).
    pub fn t1_decode(&mut self, p_manager: &mut dyn event::EventReporter) -> Result<(), TcdError> {
        // Borrowed self.tcd_image/tcp derefs + the still-unsafe self-aliasing
        // opj_t1_decode_cblks call (raw tilec pointing into self) stay here.
        /// Waits for all queued pool jobs when dropped, including on unwind:
        /// the jobs hold raw pointers to `p_manager_mutex`, `decode_ok` and the
        /// reporter, all of which live in this stack frame.
        struct WaitOnDrop(Option<NonNull<thread::RustThreadPool>>);
        impl Drop for WaitOnDrop {
            fn drop(&mut self) {
                // SAFETY: `thread_pool` is a live view of the pool owned by
                // the codec, which outlives the tcd decode call.
                thread::opj_thread_pool_wait_completion(self.0.map(|tp| unsafe { tp.as_ref() }), 0);
            }
        }

        unsafe {
            let l_tile = (*self.tcd_image).tiles;
            let numcomps = (*l_tile).numcomps as usize;
            // Per-component coding style, copied out up front (indexing the
            // tccp storage instead of walking the raw `tccps` pointer).
            let tccp_params: Vec<(u32, i32, u32)> = {
                let tccps = &(*self.tcp).tccps_storage;
                if tccps.len() < numcomps {
                    return Err(TcdError::InvalidComponent);
                }
                tccps[..numcomps]
                    .iter()
                    .map(|c| (c.cblksty, c.roishift, c.qmfbid))
                    .collect()
            };
            let mut decode_ok = true;
            // Shared with every job of every component: created once, then
            // only accessed atomically through `t1::pret_flag` until all jobs
            // are done (a fresh `&mut decode_ok` per component would both race
            // with running jobs and invalidate the pointers they hold).
            let decode_ok_handle = NonNull::from(&mut decode_ok);
            // Same for the reporter: one raw handle for all jobs. The lifetime
            // is erased because jobs are `'static` boxes; `wait_guard` below
            // guarantees no job outlives this frame.
            let p_manager_handle = core::mem::transmute::<
                NonNull<dyn event::EventReporter + '_>,
                NonNull<dyn event::EventReporter>,
            >(NonNull::from(&mut *p_manager));
            let mut check_pterm = false;
            let p_manager_mutex = thread::RustMutex::default();
            // SAFETY: `wait_guard` (declared after this) waits for every job
            // holding the handle before `p_manager_mutex` is dropped.
            let p_manager_mutex_handle = thread::MutexHandle::new(&p_manager_mutex);
            // Declared after everything the jobs borrow, so it drops first.
            let wait_guard = WaitOnDrop(self.thread_pool);
            // Discard a stale flag from an earlier operation.
            let _ =
                thread::opj_thread_pool_take_job_panicked(self.thread_pool.map(|tp| tp.as_ref()));

            if (*self.tcp).num_layers_to_decode == (*self.tcp).numlayers
                && tccp_params
                    .first()
                    .is_some_and(|&(cblksty, _, _)| cblksty & J2K_CCP_CBLKSTY_PTERM != 0)
            {
                check_pterm = true;
            }

            for (compno, &(cblksty, roishift, qmfbid)) in tccp_params.iter().enumerate() {
                if !self.used_component.is_empty() && !self.used_component[compno] {
                    continue;
                }

                t1::opj_t1_decode_cblks(
                    self,
                    decode_ok_handle,
                    compno as u32,
                    cblksty,
                    roishift,
                    qmfbid,
                    p_manager_handle,
                    p_manager_mutex_handle,
                    check_pterm,
                );
                if !t1::pret_flag(decode_ok_handle).load(core::sync::atomic::Ordering::Relaxed) {
                    break;
                }
            }

            drop(wait_guard);
            // All jobs are finished: plain accesses are fine again.
            let decode_ok = t1::pret_flag(decode_ok_handle).load(core::sync::atomic::Ordering::Relaxed);
            if thread::opj_thread_pool_take_job_panicked(self.thread_pool.map(|tp| tp.as_ref())) {
                p_manager.emit(event::EventKind::Error, "Tier-1 decoding job panicked");
                return Err(TcdError::T1DecodeFailed);
            }
            if decode_ok {
                Ok(())
            } else {
                Err(TcdError::T1DecodeFailed)
            }
        }
    }

    /// Original C function: `opj_tcd_dwt_decode` (openjpeg/src/lib/openjp2/tcd.c:2083).
    ///
    /// # Invariants
    ///
    /// `p_tcd` must contain valid TCP/TCD/image pointers, and each selected tile
    /// component must satisfy the raw-buffer invariants required by the lower DWT
    /// decode routines.
    pub fn dwt_decode(&mut self) -> Result<(), TcdError> {
        let whole = self.whole_tile_decoding;
        let tp = self.thread_pool;
        let tcp_ptr = self.tcp;
        let image_ptr = self.image;
        let tile = self
            .tcd_image_storage
            .as_mut()
            .unwrap()
            .tile_storage
            .as_mut()
            .unwrap();
        let numcomps = tile.numcomps as usize;

        for compno in 0..numcomps {
            if !self.used_component.is_empty() && !self.used_component[compno] {
                continue;
            }
            // Safety: self.tcp / self.image are borrowed views into the live cp / image.
            let Some((qmfbid, p2)) = (unsafe { &*tcp_ptr })
                .tccps_storage
                .get(compno)
                .map(|c| (c.qmfbid, c.p2.is_active().then(|| c.p2.clone())))
            else {
                return Err(TcdError::InvalidComponent);
            };
            let Some(resno_decoded) = (unsafe { &*image_ptr })
                .comps_storage
                .get(compno)
                .map(|c| c.resno_decoded)
            else {
                return Err(TcdError::InvalidComponent);
            };
            let tilec = &mut tile.comps[compno];
            let res = if let Some(p2) = p2 {
                // T.801 Annexes F and H (always a whole tile-component, see
                // `decode_tile`).
                p2wave::decode_tilec(tilec, resno_decoded + 1, &p2, qmfbid == 1)
            } else if qmfbid == 1 {
                dwt::opj_dwt_decode(whole, tp, tilec, resno_decoded + 1)
            } else {
                dwt::opj_dwt_decode_real(whole, tp, tilec, resno_decoded + 1)
            };
            if res.is_err() {
                return Err(TcdError::DwtDecodeFailed);
            }
        }

        Ok(())
    }
}

// The 9/7 (irreversible) MCT path works on f32 bit-patterns stored in the
// i32 tile buffer (C type-puns via `*(float*)`).
use super::dwt::i32_as_f32_mut as samples_as_f32_mut;

impl opj_tcd {
    /// Original C function: `opj_tcd_mct_decode` (openjpeg/src/lib/openjp2/tcd.c:2114).
    pub fn mct_decode(&mut self, p_manager: &mut dyn event::EventReporter) -> bool {
        let image_ptr = self.image;
        let tcp_ptr = self.tcp;
        let whole = self.whole_tile_decoding;
        // Safety: self.tcp / self.image are borrowed views into the live cp / caller
        // image (separate allocations from self's tile storage).
        let tcp = unsafe { &*tcp_ptr };
        let image = unsafe { &*image_ptr };

        if tcp.mct == 0 || !self.used_component.is_empty() {
            return true;
        }

        let tile = self
            .tcd_image_storage
            .as_mut()
            .unwrap()
            .tile_storage
            .as_mut()
            .unwrap();
        let numcomps = tile.numcomps as usize;
        if numcomps == 0 {
            return true;
        }
        if tile.comps.len() < numcomps
            || image.comps_storage.len() < numcomps
            || tcp.tccps_storage.is_empty()
        {
            p_manager.emit(event::EventKind::Error, "Inconsistent number of components");
            return false;
        }
        let qmfbid = tcp.tccps_storage[0].qmfbid;
        let resno = |c: usize| image.comps_storage[c].resno_decoded;
        let dim_error = |p_manager: &mut dyn event::EventReporter| {
            p_manager.emit(
                event::EventKind::Error,
                "Tiles don't all have the same dimension. Skip the MCT step.",
            );
            false
        };

        // Sample count + cross-component dimension validation (all reads).
        let l_samples = if whole {
            let m0 = tile.comps[0].minimum_num_resolutions;
            let res_at = |c: usize| {
                m0.checked_sub(1)
                    .and_then(|r| tile.comps[c].resolutions_storage.get(r as usize))
            };
            let Some(r0) = res_at(0) else {
                return dim_error(p_manager);
            };
            let samples = (r0.x1 - r0.x0) as usize * (r0.y1 - r0.y0) as usize;
            if numcomps >= 3 {
                if m0 != tile.comps[1].minimum_num_resolutions
                    || m0 != tile.comps[2].minimum_num_resolutions
                {
                    return dim_error(p_manager);
                }
                let (Some(r1), Some(r2)) = (res_at(1), res_at(2)) else {
                    return dim_error(p_manager);
                };
                if resno(0) != resno(1)
                    || resno(0) != resno(2)
                    || (r1.x1 - r1.x0) as usize * (r1.y1 - r1.y0) as usize != samples
                    || (r2.x1 - r2.x0) as usize * (r2.y1 - r2.y0) as usize != samples
                {
                    return dim_error(p_manager);
                }
            }
            samples
        } else {
            let res_at = |c: usize| tile.comps[c].resolutions_storage.get(resno(c) as usize);
            let win_samples = |r: &opj_tcd_resolution| {
                r.win_x1.saturating_sub(r.win_x0) as usize
                    * r.win_y1.saturating_sub(r.win_y0) as usize
            };
            let Some(r0) = res_at(0) else {
                return dim_error(p_manager);
            };
            let samples = win_samples(r0);
            if numcomps >= 3 {
                let (Some(r1), Some(r2)) = (res_at(1), res_at(2)) else {
                    return dim_error(p_manager);
                };
                if resno(0) != resno(1)
                    || resno(0) != resno(2)
                    || win_samples(r1) != samples
                    || win_samples(r2) != samples
                {
                    return dim_error(p_manager);
                }
            }
            samples
        };

        // Select a tile component's live sample buffer (decode: data / data_win are the
        // cached as_mut_ptr()s of the *_storage siblings).
        fn sel(c: &mut opj_tcd_tilecomp, whole: bool, n: usize) -> &mut [i32] {
            if whole {
                &mut c.data_storage[..n]
            } else {
                &mut c.data_win_storage[..n]
            }
        }
        // Every buffer the transform touches must hold `l_samples` values. C only
        // validates the first three components, so a custom (mct == 2) transform
        // over components of different sizes overflowed their buffers there.
        let n_used = if tcp.mct == 2 { numcomps } else { 3 };
        if numcomps >= 3
            && tile.comps[..n_used].iter().any(|c| {
                let len = if whole {
                    c.data_storage.len()
                } else {
                    c.data_win_storage.len()
                };
                len < l_samples
            })
        {
            return dim_error(p_manager);
        }

        if numcomps >= 3 {
            if tcp.mct == 2 {
                if tcp.m_mct_decoding_matrix.is_null() {
                    return true;
                }
                // The decoding matrix is numcomps x numcomps f32 (C allocates
                // image->numcomps^2); validate rather than trust the raw pointer.
                let Some(l_decoding_matrix) = numcomps
                    .checked_mul(numcomps)
                    .and_then(|n| tcp.m_mct_decoding_matrix_storage.get(..n))
                else {
                    p_manager.emit(event::EventKind::Error, "Invalid MCT decoding matrix size");
                    return false;
                };
                let mut l_data: Vec<&mut [f32]> = tile
                    .comps
                    .iter_mut()
                    .take(numcomps)
                    .map(|c| samples_as_f32_mut(sel(c, whole, l_samples)))
                    .collect();
                if mct::opj_mct_decode_custom(l_decoding_matrix, &mut l_data, l_samples).is_err() {
                    return false;
                }
            } else {
                let [c0, c1, c2, ..] = &mut tile.comps[..] else {
                    return false;
                };
                if qmfbid == 1 {
                    mct::opj_mct_decode(
                        sel(c0, whole, l_samples),
                        sel(c1, whole, l_samples),
                        sel(c2, whole, l_samples),
                    );
                } else {
                    mct::opj_mct_decode_real(
                        samples_as_f32_mut(sel(c0, whole, l_samples)),
                        samples_as_f32_mut(sel(c1, whole, l_samples)),
                        samples_as_f32_mut(sel(c2, whole, l_samples)),
                    );
                }
            }
        } else {
            p_manager.emit(
                event::EventKind::Error,
                "Number of components is inconsistent with a MCT. Skip the MCT step.",
            );
        }

        true
    }

    /// Original C function: `opj_tcd_dc_level_shift_decode` (openjpeg/src/lib/openjp2/tcd.c:2265).
    ///
    /// # Invariants
    ///
    /// `p_tcd` must contain valid TCP/TCD/image pointers, and each decoded tile
    /// component data/data-window buffer must be writable for the selected decode
    /// geometry.
    pub fn dc_level_shift_decode(&mut self) -> Result<(), TcdError> {
        let tcp_ptr = self.tcp;
        let image_ptr = self.image;
        let whole = self.whole_tile_decoding;
        let tile = self
            .tcd_image_storage
            .as_mut()
            .unwrap()
            .tile_storage
            .as_mut()
            .unwrap();
        let numcomps = tile.numcomps as usize;

        for compno in 0..numcomps {
            if !self.used_component.is_empty() && !self.used_component[compno] {
                continue;
            }
            let l_tile_comp = &mut tile.comps[compno];
            // Safety: self.tcp / self.image are borrowed views into the live cp / caller
            // image; index their storage per component and copy the scalars we need.
            let (qmfbid, shift) = unsafe {
                let tcp = &*tcp_ptr;
                let c = tcp
                    .tccps_storage
                    .get(compno)
                    .ok_or(TcdError::InvalidComponent)?;
                (c.qmfbid, c.m_dc_level_shift)
            };
            let (resno_decoded, sgnd, prec) = unsafe {
                let image = &*image_ptr;
                let ic = image
                    .comps_storage
                    .get(compno)
                    .ok_or(TcdError::InvalidComponent)?;
                (ic.resno_decoded, ic.sgnd, ic.prec)
            };

            // Compute geometry from the resolutions (immutable) before the mutable
            // sample-buffer borrow; `use_win` selects data_win vs data (both are cached
            // as_mut_ptr()s of their *_storage siblings on the decode path).
            let (l_width, l_height, l_stride, use_win) =
                tilecomp_output_geometry(l_tile_comp, resno_decoded, whole)
                    .ok_or(TcdError::InconsistentTileData)?;

            let (l_min, l_max) = sample_range(prec, sgnd != 0);

            if l_width != 0 && l_height != 0 {
                let data = if use_win {
                    &mut l_tile_comp.data_win_storage[..]
                } else {
                    &mut l_tile_comp.data_storage[..]
                };
                let w = l_width as usize;
                let row_stride = w + l_stride as usize;
                // Validate once that every row lies inside the buffer, so the
                // row slicing below cannot panic.
                if required_samples(l_width, l_height, l_stride) > data.len() {
                    return Err(TcdError::InconsistentTileData);
                }
                // Hoist the per-component `qmfbid` branch out of the pixel loop, and
                // walk each row as a slice (`iter_mut`) so the inner loop has no
                // per-pixel bounds check. Math is identical to the C reference.
                if qmfbid == 1 {
                    for row in 0..l_height as usize {
                        let base = row * row_stride;
                        for v in &mut data[base..base + w] {
                            *v = v.wrapping_add(shift).clamp(l_min, l_max);
                        }
                    }
                } else {
                    // f32 clamp bounds for the SSE path: pre-bounding the float to
                    // [l_min-shift, l_max-shift] keeps cvtps2dq from overflowing and
                    // lands the +shift result exactly in [l_min, l_max]. The bounds
                    // must be f32-exact (true for every <=24-bit image); wider
                    // precision falls back to the scalar path.
                    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
                    let sse_bounds: Option<(f32, f32)> = {
                        let lo_i = l_min as i64 - shift as i64;
                        let hi_i = l_max as i64 - shift as i64;
                        if lo_i.unsigned_abs() <= (1 << 24)
                            && hi_i.unsigned_abs() <= (1 << 24)
                            && std::is_x86_feature_detected!("sse2")
                        {
                            Some((lo_i as f32, hi_i as f32))
                        } else {
                            None
                        }
                    };
                    for row in 0..l_height as usize {
                        let base = row * row_stride;
                        let r = &mut data[base..base + w];
                        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
                        if let Some((lo_f, hi_f)) = sse_bounds {
                            if w >= 4 {
                                // Safety: sse2 confirmed present; `r` has length `w >= 4`.
                                unsafe {
                                    dc_simd::dc_level_shift_float_row_sse2(
                                        r.as_mut_ptr(),
                                        w,
                                        shift,
                                        lo_f,
                                        hi_f,
                                    );
                                }
                                continue;
                            }
                        }
                        // Scalar fallback. The i32 slot holds an f32 bit-pattern
                        // (C `*(float*)ptr`). saturating_add + clamp replaces the
                        // explicit >i32::MAX / <i32::MIN guards: f32->i64 saturates,
                        // saturating_add avoids the i64 overflow the guards guarded
                        // against, and the final clamp yields the same value —
                        // byte-identical, branch-free.
                        for v in r.iter_mut() {
                            let l_value = f32::from_bits(*v as u32);
                            *v = (opj_includes::opj_lrintf(l_value) as i64)
                                .saturating_add(shift as i64)
                                .clamp(l_min as i64, l_max as i64)
                                as i32;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Original C function: `opj_tcd_get_encoder_input_buffer_size` (openjpeg/src/lib/openjp2/tcd.c:2438).
    ///
    /// # Invariants
    ///
    /// `p_tcd.image`, `p_tcd.tcd_image`, `(*p_tcd.tcd_image).tiles`, and the image
    /// component buffer must be valid for the image component count. The public API
    /// takes `&opj_tcd`, but the translated TCD/image ownership fields are still
    /// raw pointers until the surrounding structs are fully owned Rust values.
    pub fn get_encoder_input_buffer_size(&self) -> usize {
        let mut l_data_size = 0usize;
        // Safety: self.image is a borrowed view of the caller's live image, set at
        // tile init; the one genuinely borrowed pointer (no storage sibling).
        let image = unsafe { &*self.image };
        let tile = self
            .tcd_image_storage
            .as_ref()
            .unwrap()
            .tile_storage
            .as_ref()
            .unwrap();
        let Some(image_components) = image.comps_storage.get(..image.numcomps as usize) else {
            // Can never match a caller buffer, so copy_tile_data rejects it.
            return usize::MAX;
        };

        for (l_img_comp, l_tilec) in image_components.iter().zip(tile.comps.iter()) {
            let mut l_size_comp = l_img_comp.prec >> 3;
            let l_remaining = l_img_comp.prec & 7;

            if l_remaining != 0 {
                l_size_comp += 1;
            }

            if l_size_comp == 3 {
                l_size_comp = 4;
            }

            // Saturating: an overflowing size can never match the caller's
            // buffer length, so copy_tile_data rejects it.
            l_data_size = l_data_size.saturating_add(
                (l_size_comp as usize).saturating_mul(tilecomp_sample_count(l_tilec)),
            );
        }

        l_data_size
    }

    /// Original C function: `opj_tcd_dc_level_shift_encode` (openjpeg/src/lib/openjp2/tcd.c:2469).
    ///
    /// # Invariants
    ///
    /// `p_tcd` must contain valid TCP/TCD tile pointers, and each tile component's
    /// data buffer must be writable for its full tile sample count.
    pub fn dc_level_shift_encode(&mut self) -> Result<(), TcdError> {
        // Safety: self.tcp is a borrowed view of the live cp's tcp.
        let tcp = unsafe { &*self.tcp };
        let tile = self
            .tcd_image_storage
            .as_mut()
            .unwrap()
            .tile_storage
            .as_mut()
            .unwrap();
        let numcomps = tile.numcomps as usize;
        if tcp.tccps_storage.len() < numcomps || tile.comps.len() < numcomps {
            return Err(TcdError::InvalidComponent);
        }

        for (l_tile_comp, l_tccp) in tile.comps[..numcomps]
            .iter_mut()
            .zip(&tcp.tccps_storage[..numcomps])
        {
            let data = tilecomp_encode_samples(l_tile_comp)?;
            let shift = l_tccp.m_dc_level_shift;
            if l_tccp.qmfbid == 1 {
                for v in data.iter_mut() {
                    *v = v.wrapping_sub(shift);
                }
            } else {
                // Stores the f32 bit pattern in the i32 slot (C `*(float*)ptr`).
                for v in data.iter_mut() {
                    *v = (v.wrapping_sub(shift) as f32).to_bits() as i32;
                }
            }
        }
        Ok(())
    }

    /// Original C function: `opj_tcd_mct_encode` (openjpeg/src/lib/openjp2/tcd.c:2507).
    ///
    /// # Invariants
    ///
    /// `p_tcd` must contain valid TCP/TCD tile pointers, and tile-component sample
    /// buffers must be valid for the tile geometry used to build MCT input slices.
    pub fn mct_encode(&mut self) -> Result<(), TcdError> {
        // Safety: self.tcp is a borrowed view of the live cp's tcp.
        let tcp = unsafe { &*self.tcp };
        if tcp.mct == 0 {
            return Ok(());
        }
        let tile = self
            .tcd_image_storage
            .as_mut()
            .unwrap()
            .tile_storage
            .as_mut()
            .unwrap();
        let numcomps = tile.numcomps as usize;
        if tile.comps.len() < numcomps || numcomps == 0 {
            return Err(TcdError::MctEncodeFailed);
        }
        let samples = tilecomp_sample_count(&tile.comps[0]);

        if tcp.mct == 2 {
            if tcp.m_mct_coding_matrix.is_null() {
                return Ok(());
            }
            let l_coding_matrix = numcomps
                .checked_mul(numcomps)
                .and_then(|n| tcp.m_mct_coding_matrix_storage.get(..n))
                .ok_or(TcdError::MctEncodeFailed)?;
            let mut l_data = Vec::<&mut [i32]>::with_capacity(numcomps);
            for comp in tile.comps[..numcomps].iter_mut() {
                // All components must have the size of the first one.
                if tilecomp_sample_count(comp) != samples {
                    return Err(TcdError::MctEncodeFailed);
                }
                l_data.push(tilecomp_encode_samples(comp)?);
            }

            if mct::opj_mct_encode_custom(l_coding_matrix, &mut l_data, samples).is_err() {
                return Err(TcdError::MctEncodeFailed);
            }
        } else {
            let [c0, c1, c2, ..] = &mut tile.comps[..numcomps] else {
                return Err(TcdError::MctEncodeFailed);
            };
            if tilecomp_sample_count(c1) != samples || tilecomp_sample_count(c2) != samples {
                return Err(TcdError::MctEncodeFailed);
            }
            let (d0, d1, d2) = (
                tilecomp_encode_samples(c0)?,
                tilecomp_encode_samples(c1)?,
                tilecomp_encode_samples(c2)?,
            );
            let qmfbid = tcp.tccps_storage.first().map_or(1, |c| c.qmfbid);
            if qmfbid == 0 {
                mct::opj_mct_encode_real(
                    samples_as_f32_mut(d0),
                    samples_as_f32_mut(d1),
                    samples_as_f32_mut(d2),
                );
            } else {
                mct::opj_mct_encode(d0, d1, d2);
            }
        }

        Ok(())
    }

    /// Original C function: `opj_tcd_dwt_encode` (openjpeg/src/lib/openjp2/tcd.c:2565).
    ///
    /// # Invariants
    ///
    /// `p_tcd` must contain valid TCP/TCD tile pointers, and each tile component
    /// must satisfy the raw-buffer invariants required by the lower DWT routines.
    pub fn dwt_encode(&mut self) -> Result<(), TcdError> {
        let tp = self.thread_pool;
        let tcp_ptr = self.tcp;
        let tile = self
            .tcd_image_storage
            .as_mut()
            .unwrap()
            .tile_storage
            .as_mut()
            .unwrap();
        let numcomps = tile.numcomps as usize;

        for compno in 0..numcomps {
            // Safety: self.tcp is a borrowed view into the live cp's tcps.
            let Some(tccp) = (unsafe { &*tcp_ptr }).tccps_storage.get(compno) else {
                return Err(TcdError::DwtEncodeFailed);
            };
            let qmfbid = tccp.qmfbid;
            let p2 = tccp.p2.is_active().then_some(&tccp.p2);
            let tilec = &mut tile.comps[compno];
            let res = if let Some(p2) = p2 {
                // T.801 kernels / decompositions (p2wave).
                let numres = tilec.numresolutions;
                p2wave::transform_tilec(tilec, numres, p2, qmfbid == 1, true)
            } else if qmfbid == 1 {
                dwt::opj_dwt_encode(tp, tilec)
            } else if qmfbid == 0 {
                dwt::opj_dwt_encode_real(tp, tilec)
            } else {
                Ok(())
            };
            if res.is_err() {
                return Err(TcdError::DwtEncodeFailed);
            }
            // Tier-1 shifts reversible coefficients left by six and then
            // takes their magnitude. Neither wraparound nor i32::MIN is
            // representable. Check high precisions and custom transforms.
            if qmfbid == 1 {
                // The reversible LL exponent equals the component precision.
                let prec = tccp.stepsizes_storage.first().ok_or(TcdError::DwtEncodeFailed)?.expn;
                const MAX: u32 = (i32::MAX >> t1::T1_NMSEDEC_FRACBITS) as u32;
                if (prec >= 20 || p2.is_some())
                    && tilecomp_encode_samples(tilec)?.iter().any(|v| v.unsigned_abs() > MAX)
                {
                    return Err(TcdError::T1EncodeFailed);
                }
            }
        }

        Ok(())
    }

    /// Original C function: `opj_tcd_t1_encode` (openjpeg/src/lib/openjp2/tcd.c:2590).
    ///
    /// # Invariants
    ///
    /// `p_tcd` must contain valid TCP/TCD/image pointers and tile code-block state
    /// accepted by the lower T1 encoder.
    pub fn t1_encode(&mut self) -> Result<(), TcdError> {
        let tp = self.thread_pool;
        let tcp_ptr = self.tcp;
        let image_ptr = self.image;

        // Safety: self.tcp / self.image are borrowed views into the live cp / image.
        let (l_mct_norms, l_mct_numcomps): (&[f64], u32) = unsafe {
            let tcp = &*tcp_ptr;
            if tcp.mct == 1 {
                if tcp.tccps_storage[0].qmfbid == 0 {
                    (&mct::opj_mct_get_mct_norms_real()[..], 3)
                } else {
                    (&mct::opj_mct_get_mct_norms()[..], 3)
                }
            } else if tcp.mct_norms.is_null() {
                // No MCT norms (null in C) → empty slice; getwmsedec treats it as absent.
                (&[][..], (*image_ptr).numcomps)
            } else {
                // `mct_norms` caches `mct_norms_storage`; use the bounds-checked
                // storage (numcomps entries) instead of the raw pointer.
                let numcomps = (*image_ptr).numcomps;
                match tcp.mct_norms_storage.get(..numcomps as usize) {
                    Some(norms) => (norms, numcomps),
                    None => return Err(TcdError::T1EncodeFailed),
                }
            }
        };

        let tile = self
            .tcd_image_storage
            .as_mut()
            .unwrap()
            .tile_storage
            .as_mut()
            .unwrap();

        // Safety: tcp_ptr is the borrowed cp tcp (disjoint from the tile taken from
        // tcd_image_storage).
        let tcp = unsafe { &*tcp_ptr };
        // HT code-blocks code every HT set only when rate allocation can
        // truncate them (several layers, a rate or distortion target, or the
        // fixed layer allocation); otherwise only the full-precision one.
        // Safety: `self.cp` is the live coding-parameter view set by
        // `init_encode` (as for `tcp_ptr` above).
        let fixed_alloc = unsafe {
            (*self.cp).m_specific_param.m_enc.m_quality_layer_alloc_strategy
                == j2k::QualityLayerAllocationStrategy::FixedLayer
        };
        let ht_all_sets =
            tcp.numlayers > 1 || tcp.rates[0] > 0.0 || tcp.distoratio[0] > 0.0 || fixed_alloc;
        let ok = t1::opj_t1_encode_cblks(tp, tile, tcp, l_mct_norms, l_mct_numcomps, ht_all_sets);
        if ok {
            Ok(())
        } else {
            Err(TcdError::T1EncodeFailed)
        }
    }

    /// Original C function: `opj_tcd_t2_encode` (openjpeg/src/lib/openjp2/tcd.c:2616).
    pub fn t2_encode(
        &mut self,
        p_dest_data: &mut [u8],
        p_cstr_info: Option<&mut openjpeg::opj_codestream_info>,
        p_marker_info: Option<&mut opj_tcd_marker_info>,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, TcdError> {
        // Borrowed self.image/cp/tcp/tcd_image derefs stay in this localized block;
        // opj_t2_encode_packets now takes Option<&mut> index/marker args.
        unsafe {
            let mut l_t2 = t2::T2::create(&mut *self.image, &mut *self.cp);
            let tile = &mut *(*self.tcd_image).tiles;

            l_t2.encode_packets(
                self.tcd_tileno,
                tile,
                (*self.tcp).numlayers,
                p_dest_data,
                p_cstr_info,
                p_marker_info,
                self.tp_num,
                self.tp_pos,
                self.cur_pino,
                t2::T2Mode::FinalPass,
                p_manager,
            )
            .map_err(|_| TcdError::T2EncodeFailed)
        }
    }

    /// Original C function: `opj_tcd_rate_allocate_encode` (openjpeg/src/lib/openjp2/tcd.c:2657).
    pub fn rate_allocate_encode(
        &mut self,
        p_dest_data: &mut [u8],
        p_cstr_info: Option<&mut openjpeg::opj_codestream_info>,
        p_manager: &mut dyn event::EventReporter,
    ) {
        let cp_ptr = self.cp;

        let mut p_cstr_info = p_cstr_info;
        if let Some(cstr_info) = p_cstr_info.as_deref_mut() {
            cstr_info.index_write = 0;
        }

        // Safety: self.cp is a borrowed view of the live cp.
        let strategy = unsafe {
            (*cp_ptr)
                .m_specific_param
                .m_enc
                .m_quality_layer_alloc_strategy
        };
        if strategy == j2k::QualityLayerAllocationStrategy::RateDistortionRatio
            || strategy == j2k::QualityLayerAllocationStrategy::FixedDistortionRatio
        {
            self.rateallocate(p_dest_data, p_cstr_info, p_manager);
        } else {
            self.rateallocate_fixed();
        }
    }

    /// Original C function: `opj_tcd_copy_tile_data` (openjpeg/src/lib/openjp2/tcd.c:2687).
    ///
    /// # Invariants
    ///
    /// `p_tcd` must contain valid image/TCD tile pointers, each tile component
    /// destination buffer must be valid for its component sample count, and `p_src`
    /// must contain the complete packed tile payload for those components.
    pub fn copy_tile_data(&mut self, p_src: &[u8]) -> Result<(), TcdError> {
        // Safety: self.image is a borrowed view of the caller's image; the tile
        // comes from self's owned storage.
        unsafe {
            let l_data_size = self.get_encoder_input_buffer_size();
            if l_data_size != p_src.len() {
                return Err(TcdError::TileDataSizeMismatch {
                    expected: l_data_size,
                    actual: p_src.len(),
                });
            }

            let image = &*self.image;
            let tile = &mut *(*self.tcd_image).tiles;
            let image_components = image
                .comps_storage
                .get(..image.numcomps as usize)
                .ok_or(TcdError::InvalidComponent)?;
            let mut src_offset = 0usize;

            for (l_img_comp, l_tilec) in image_components.iter().zip(tile.comps.iter_mut()) {
                let mut l_size_comp = l_img_comp.prec >> 3;
                let l_remaining = l_img_comp.prec & 7;
                let l_nb_elem = tilecomp_sample_count(l_tilec);

                if l_remaining != 0 {
                    l_size_comp += 1;
                }

                if l_size_comp == 3 {
                    l_size_comp = 4;
                }

                let dest = tilecomp_encode_samples(l_tilec)?;
                if l_size_comp == 1 {
                    let src = &p_src[src_offset..src_offset + l_nb_elem];
                    if l_img_comp.sgnd != 0 {
                        for (sample, dest_sample) in src.iter().zip(dest.iter_mut()) {
                            *dest_sample = (*sample as i8) as i32;
                        }
                    } else {
                        for (sample, dest_sample) in src.iter().zip(dest.iter_mut()) {
                            *dest_sample = *sample as i32;
                        }
                    }
                    src_offset += l_nb_elem;
                } else if l_size_comp == 2 {
                    let src = &p_src[src_offset..src_offset + l_nb_elem * size_of::<i16>()];
                    if l_img_comp.sgnd != 0 {
                        for (sample, dest_sample) in
                            src.as_chunks::<2>().0.iter().zip(dest.iter_mut())
                        {
                            *dest_sample = i32::from(i16::from_ne_bytes(*sample));
                        }
                    } else {
                        for (sample, dest_sample) in
                            src.as_chunks::<2>().0.iter().zip(dest.iter_mut())
                        {
                            *dest_sample = i32::from(u16::from_ne_bytes(*sample));
                        }
                    }
                    src_offset += l_nb_elem * size_of::<i16>();
                } else if l_size_comp == 4 {
                    let src = &p_src[src_offset..src_offset + l_nb_elem * size_of::<i32>()];
                    for (sample, dest_sample) in
                        src.as_chunks::<4>().0.iter().zip(dest.iter_mut())
                    {
                        *dest_sample = i32::from_ne_bytes(*sample);
                    }
                    src_offset += l_nb_elem * size_of::<i32>();
                }
            }

            Ok(())
        }
    }
}

/// Number of samples of a tile component (`(x1 - x0) * (y1 - y0)`).
fn tilecomp_sample_count(tilec: &opj_tcd_tilecomp) -> usize {
    tilec.x1.saturating_sub(tilec.x0).max(0) as usize
        * tilec.y1.saturating_sub(tilec.y0).max(0) as usize
}

/// The encoder-side sample buffer of a tile component, as a slice of exactly
/// `tilecomp_sample_count` samples.
///
/// On the encode path `data` either points into `data_storage` (owned) or
/// aliases the caller's image component buffer for single-tile images, so it
/// cannot always be expressed as an owned slice.
pub(crate) fn tilecomp_encode_samples(tilec: &mut opj_tcd_tilecomp) -> Result<&mut [i32], TcdError> {
    let n = tilecomp_sample_count(tilec);
    if n == 0 {
        return Ok(&mut []);
    }
    if tilec.data.is_null() {
        return Err(TcdError::InconsistentTileData);
    }
    if tilec.owns_data {
        // `data` is the cached pointer of `data_storage`: use the safe slice.
        if tilec.data == tilec.data_storage.as_mut_ptr() && tilec.data_storage.len() >= n {
            return Ok(&mut tilec.data_storage[..n]);
        }
        return Err(TcdError::InconsistentTileData);
    }
    // SAFETY: a non-owned `data` is set by j2k to the image component buffer,
    // which holds the full component (w * h >= tile-component samples for the
    // single-tile case it is used in) and outlives the encode call; it is not
    // otherwise borrowed while this slice lives (exclusive `&mut tilec`).
    Ok(unsafe { core::slice::from_raw_parts_mut(tilec.data, n) })
}

/// Returns `(width, height, stride, use_data_win)` of the decoded samples of
/// `tilec` at resolution `resno_decoded`, as used by the DC level shift and the
/// tile output copy. `None` if the resolution indices or extents are invalid.
pub(crate) fn tilecomp_output_geometry(
    tilec: &opj_tcd_tilecomp,
    resno_decoded: u32,
    whole: bool,
) -> Option<(u32, u32, u32, bool)> {
    let l_res = tilec.resolutions_storage.get(resno_decoded as usize)?;
    if !whole {
        Some((
            l_res.win_x1.checked_sub(l_res.win_x0)?,
            l_res.win_y1.checked_sub(l_res.win_y0)?,
            0,
            true,
        ))
    } else {
        let full_res = tilec
            .resolutions_storage
            .get(tilec.minimum_num_resolutions.checked_sub(1)? as usize)?;
        let width = u32::try_from(l_res.x1.checked_sub(l_res.x0)?).ok()?;
        let height = u32::try_from(l_res.y1.checked_sub(l_res.y0)?).ok()?;
        let full_width = u32::try_from(full_res.x1.checked_sub(full_res.x0)?).ok()?;
        Some((width, height, full_width.checked_sub(width)?, false))
    }
}

/// Number of samples a `width x height` region with `stride` extra samples per
/// row spans in its buffer (0 for an empty region).
fn required_samples(width: u32, height: u32, stride: u32) -> usize {
    if width == 0 || height == 0 {
        return 0;
    }
    (height as usize - 1) * (width as usize + stride as usize) + width as usize
}

/// `(min, max)` sample values for a component of `prec` bits. Identical to the
/// C expressions for 1 <= prec <= 31; other precisions (rejected by j2k) are
/// clamped instead of overflowing the shifts.
fn sample_range(prec: u32, sgnd: bool) -> (i32, i32) {
    let prec = prec.min(32);
    if prec == 0 {
        return (0, 0);
    }
    if sgnd {
        let half = 1i64 << (prec - 1);
        (
            (-half).max(i64::from(i32::MIN)) as i32,
            (half - 1).min(i64::from(i32::MAX)) as i32,
        )
    } else {
        (0, ((1i64 << prec) - 1).min(i64::from(i32::MAX)) as i32)
    }
}

/// Original C function: `opj_tcd_is_band_empty` (openjpeg/src/lib/openjp2/tcd.c:2775).
pub fn opj_tcd_is_band_empty(band: &opj_tcd_band) -> bool {
    (band.x1 - band.x0 == 0) || (band.y1 - band.y0 == 0)
}

/// Original C function: `opj_tcd_is_subband_area_of_interest` (openjpeg/src/lib/openjp2/tcd.c:2780).
pub fn opj_tcd_is_subband_area_of_interest(
    tcp: &j2k::opj_tcp,
    image: &openjpeg::opj_image,
    tile: &opj_tcd_tile,
    win_x0: u32,
    win_y0: u32,
    win_x1: u32,
    win_y1: u32,
    compno: u32,
    resno: u32,
    bandno: u32,
    band_x0: u32,
    band_y0: u32,
    band_x1: u32,
    band_y1: u32,
) -> bool {
    let tccp = &tcp.tccps_storage[compno as usize];
    if tccp.p2.is_active() {
        // Decoded whole (T.801 kernels can be arbitrarily long).
        return true;
    }
    let filter_margin = if tccp.qmfbid == 1 { 2 } else { 3 };
    let tilec = &tile.comps[compno as usize];
    let image_comp = &image.comps_storage[compno as usize];

    let tcx0 = (tilec.x0 as u32).max(win_x0.div_ceil(image_comp.dx));
    let tcy0 = (tilec.y0 as u32).max(win_y0.div_ceil(image_comp.dy));
    let tcx1 = (tilec.x1 as u32).min(win_x1.div_ceil(image_comp.dx));
    let tcy1 = (tilec.y1 as u32).min(win_y1.div_ceil(image_comp.dy));
    let nb = if resno == 0 {
        tilec.numresolutions - 1
    } else {
        tilec.numresolutions - resno
    };
    let x0b = bandno & 1;
    let y0b = bandno >> 1;
    let threshold_x = if nb == 0 { 0 } else { (1u32 << (nb - 1)) * x0b };
    let threshold_y = if nb == 0 { 0 } else { (1u32 << (nb - 1)) * y0b };
    let mut tbx0 = if nb == 0 {
        tcx0
    } else if tcx0 <= threshold_x {
        0
    } else {
        u64::from(tcx0 - threshold_x).div_ceil(1u64 << nb) as u32
    };
    let mut tby0 = if nb == 0 {
        tcy0
    } else if tcy0 <= threshold_y {
        0
    } else {
        u64::from(tcy0 - threshold_y).div_ceil(1u64 << nb) as u32
    };
    let mut tbx1 = if nb == 0 {
        tcx1
    } else if tcx1 <= threshold_x {
        0
    } else {
        u64::from(tcx1 - threshold_x).div_ceil(1u64 << nb) as u32
    };
    let mut tby1 = if nb == 0 {
        tcy1
    } else if tcy1 <= threshold_y {
        0
    } else {
        u64::from(tcy1 - threshold_y).div_ceil(1u64 << nb) as u32
    };

    if tbx0 < filter_margin {
        tbx0 = 0;
    } else {
        tbx0 -= filter_margin;
    }
    if tby0 < filter_margin {
        tby0 = 0;
    } else {
        tby0 -= filter_margin;
    }
    tbx1 = tbx1.saturating_add(filter_margin);
    tby1 = tby1.saturating_add(filter_margin);

    band_x0 < tbx1 && band_y0 < tby1 && band_x1 > tbx0 && band_y1 > tby0
}

/// Original C function: `opj_tcd_is_whole_tilecomp_decoding` (openjpeg/src/lib/openjp2/tcd.c:2868).
pub fn opj_tcd_is_whole_tilecomp_decoding(
    tilec: &opj_tcd_tilecomp,
    image_comp: &openjpeg::opj_image_comp,
    win_x0: u32,
    win_y0: u32,
    win_x1: u32,
    win_y1: u32,
) -> bool {
    let tcx0 = (tilec.x0 as u32).max(win_x0.div_ceil(image_comp.dx));
    let tcy0 = (tilec.y0 as u32).max(win_y0.div_ceil(image_comp.dy));
    let tcx1 = (tilec.x1 as u32).min(win_x1.div_ceil(image_comp.dx));
    let tcy1 = (tilec.y1 as u32).min(win_y1.div_ceil(image_comp.dy));

    let shift = tilec.numresolutions - tilec.minimum_num_resolutions;
    tcx0 >= tilec.x0 as u32
        && tcy0 >= tilec.y0 as u32
        && tcx1 <= tilec.x1 as u32
        && tcy1 <= tilec.y1 as u32
        && (shift >= 32
            || (((tcx0 - tilec.x0 as u32) >> shift) == 0
                && ((tcy0 - tilec.y0 as u32) >> shift) == 0
                && ((tilec.x1 as u32 - tcx1) >> shift) == 0
                && ((tilec.y1 as u32 - tcy1) >> shift) == 0))
}

/// Original C function: `opj_tcd_marker_info_create` (openjpeg/src/lib/openjp2/tcd.c:2904).
pub fn opj_tcd_marker_info_create(need_plt: bool) -> Box<opj_tcd_marker_info> {
    Box::new(opj_tcd_marker_info {
        need_plt,
        packet_count: 0,
        p_packet_size: Vec::new(),
    })
}

/// SSE2 kernel for the float (9/7 irreversible) DC level-shift on decode.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod dc_simd {
    #[cfg(target_arch = "x86")]
    use core::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::*;

    /// Compute `clamp(lrintf(value) + shift, l_min, l_max)` for 4 lanes, where
    /// `vlo`/`vhi` are `(l_min - shift)`/`(l_max - shift)` as f32 (caller
    /// guarantees f32-exact). NaN -> 0.0 first (matching the scalar f32->int
    /// saturating cast); clamping the *float* to `[vlo, vhi]` means cvtps2dq
    /// (round-to-nearest-even, same as `lrintf`) never overflows and the
    /// `+shift` result is already within `[l_min, l_max]`, so no int clamp is
    /// needed. Pure register compute.
    #[target_feature(enable = "sse2")]
    #[inline]
    unsafe fn dc_compute(x: __m128, vlo: __m128, vhi: __m128, vshift: __m128i) -> __m128i {
        let ord = _mm_cmpord_ps(x, x); // all-ones where finite, 0 where NaN
        let x = _mm_and_ps(x, ord); // NaN -> +0.0
        let x = _mm_min_ps(_mm_max_ps(x, vlo), vhi);
        _mm_add_epi32(_mm_cvtps_epi32(x), vshift)
    }

    /// Float DC level-shift for one contiguous row of `w >= 4` samples, in place.
    /// Each i32 slot holds an f32 bit-pattern (C `*(float*)ptr`). Byte-identical
    /// to the scalar `clamp(lrintf(value) + shift, l_min, l_max)` for all finite
    /// inputs and for NaN. The trailing `< 4` samples reuse a final block that
    /// overlaps the previous one; because the transform is in place, the tail's
    /// 4 *original* values are saved up front (before the main loop can overwrite
    /// any of them) so the overlap recomputes from originals — idempotent and
    /// byte-exact. Original: the float branch of `opj_tcd_dc_level_shift_decode`
    /// (openjpeg/src/lib/openjp2/tcd.c).
    ///
    /// # Safety
    ///
    /// SSE2 must be available. `w >= 4` and `ptr` must be valid for reads and
    /// writes of `w` consecutive `i32` with no other live reference to them.
    #[target_feature(enable = "sse2")]
    pub unsafe fn dc_level_shift_float_row_sse2(
        ptr: *mut i32,
        w: usize,
        shift: i32,
        lo_f: f32,
        hi_f: f32,
    ) {
        unsafe {
            let vlo = _mm_set1_ps(lo_f);
            let vhi = _mm_set1_ps(hi_f);
            let vshift = _mm_set1_epi32(shift);
            // Save the final 4 original values before the main loop runs.
            let tail_src = if w & 3 != 0 {
                _mm_loadu_ps(ptr.add(w - 4) as *const f32)
            } else {
                _mm_setzero_ps()
            };
            let mut j = 0usize;
            while j + 4 <= w {
                let p = ptr.add(j);
                let r = dc_compute(_mm_loadu_ps(p as *const f32), vlo, vhi, vshift);
                _mm_storeu_si128(p as *mut __m128i, r);
                j += 4;
            }
            if w & 3 != 0 {
                let r = dc_compute(tail_src, vlo, vhi, vshift);
                _mm_storeu_si128(ptr.add(w - 4) as *mut __m128i, r);
            }
        }
    }
}

#[cfg(all(test, any(target_arch = "x86", target_arch = "x86_64")))]
mod dc_simd_tests {
    use super::*;

    fn lcg(seed: &mut u64) -> u32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 32) as u32
    }

    // The exact scalar reference the crate uses (and that the parity gate pins).
    fn scalar_ref(bits: i32, shift: i32, l_min: i32, l_max: i32) -> i32 {
        let x = f32::from_bits(bits as u32);
        (opj_includes::opj_lrintf(x) as i64)
            .saturating_add(shift as i64)
            .clamp(l_min as i64, l_max as i64) as i32
    }

    #[test]
    fn dc_level_shift_float_sse2_matches_scalar() {
        if !std::is_x86_feature_detected!("sse2") {
            return;
        }
        // (l_min, l_max, shift) for representative prec/sign combinations.
        let cases = [
            (0i32, 255i32, 128i32), // 8-bit unsigned
            (-128, 127, 0),         // 8-bit signed
            (0, 4095, 2048),        // 12-bit unsigned
            (-2048, 2047, 0),       // 12-bit signed
            (0, 65535, 32768),      // 16-bit unsigned
        ];
        // Edge-case float inputs (overflow, NaN, +-inf, RNE half-way points).
        let mut inputs: Vec<i32> = [
            0.0f32,
            -0.0,
            0.5,
            -0.5,
            1.5,
            2.5,
            127.4,
            127.6,
            128.0,
            255.0,
            256.0,
            -1.0,
            -128.0,
            4095.5,
            65535.9,
            1e9,
            -1e9,
            1e30,
            -1e30,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            -f32::NAN,
            f32::MAX,
            f32::MIN,
        ]
        .into_iter()
        .map(|f| f.to_bits() as i32)
        .collect();
        let mut seed = 0xDCDCu64;
        for _ in 0..300 {
            let f = (lcg(&mut seed) as f32 / u32::MAX as f32 - 0.5) * 200_000.0;
            inputs.push(f.to_bits() as i32);
        }

        for &(l_min, l_max, shift) in &cases {
            let lo_f = (l_min - shift) as f32;
            let hi_f = (l_max - shift) as f32;
            for w in [4usize, 5, 7, 8, 9, 13, 16, 17, 31] {
                for off in 0..5usize {
                    let row: Vec<i32> = (0..w)
                        .map(|k| inputs[(k * 3 + off * 7) % inputs.len()])
                        .collect();
                    let mut want = row.clone();
                    for v in want.iter_mut() {
                        *v = scalar_ref(*v, shift, l_min, l_max);
                    }
                    let mut got = row.clone();
                    unsafe {
                        dc_simd::dc_level_shift_float_row_sse2(
                            got.as_mut_ptr(),
                            w,
                            shift,
                            lo_f,
                            hi_f,
                        );
                    }
                    assert_eq!(
                        want, got,
                        "l_min={l_min} l_max={l_max} shift={shift} w={w} off={off}"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod hardening_tests {
    use super::*;

    #[test]
    fn sample_range_matches_c_and_never_overflows() {
        assert_eq!(sample_range(8, false), (0, 255));
        assert_eq!(sample_range(8, true), (-128, 127));
        assert_eq!(sample_range(31, false), (0, i32::MAX));
        assert_eq!(sample_range(31, true), (-(1 << 30), (1 << 30) - 1));
        // Out-of-spec precisions (rejected by j2k) must not panic.
        assert_eq!(sample_range(32, false), (0, i32::MAX));
        assert_eq!(sample_range(32, true), (i32::MIN, i32::MAX));
        assert_eq!(sample_range(0, true), (0, 0));
        assert_eq!(sample_range(u32::MAX, false), (0, i32::MAX));
    }

    #[test]
    fn required_samples_spans_rows() {
        assert_eq!(required_samples(0, 5, 3), 0);
        assert_eq!(required_samples(4, 0, 3), 0);
        assert_eq!(required_samples(4, 1, 3), 4);
        assert_eq!(required_samples(4, 3, 2), 2 * 6 + 4);
    }

    fn tilec_with_res(res: &[(i32, i32, i32, i32)], min_res: u32) -> opj_tcd_tilecomp {
        let mut t = opj_tcd_tilecomp {
            numresolutions: res.len() as u32,
            minimum_num_resolutions: min_res,
            ..Default::default()
        };
        t.resolutions_storage = res
            .iter()
            .map(|&(x0, y0, x1, y1)| opj_tcd_resolution {
                x0: i64::from(x0),
                y0: i64::from(y0),
                x1: i64::from(x1),
                y1: i64::from(y1),
                win_x0: 1,
                win_y0: 1,
                win_x1: 3,
                win_y1: 2,
                ..Default::default()
            })
            .collect();
        t
    }

    #[test]
    fn output_geometry_validates_indices() {
        let t = tilec_with_res(&[(0, 0, 4, 3), (0, 0, 8, 6)], 2);
        assert_eq!(
            tilecomp_output_geometry(&t, 0, true),
            Some((4, 3, 4, false))
        );
        assert_eq!(
            tilecomp_output_geometry(&t, 1, true),
            Some((8, 6, 0, false))
        );
        assert_eq!(
            tilecomp_output_geometry(&t, 0, false),
            Some((2, 1, 0, true))
        );
        // resno_decoded out of range / minimum_num_resolutions == 0.
        assert_eq!(tilecomp_output_geometry(&t, 2, true), None);
        let t0 = tilec_with_res(&[(0, 0, 4, 3)], 0);
        assert_eq!(tilecomp_output_geometry(&t0, 0, true), None);
        // Decoded resolution wider than the full one: stride would underflow.
        let bad = tilec_with_res(&[(0, 0, 9, 3), (0, 0, 8, 6)], 2);
        assert_eq!(tilecomp_output_geometry(&bad, 0, true), None);
    }

    #[test]
    fn encode_samples_rejects_missing_buffers() {
        let mut t = opj_tcd_tilecomp {
            x1: 4,
            y1: 2,
            ..Default::default()
        };
        assert_eq!(
            tilecomp_encode_samples(&mut t).err(),
            Some(TcdError::InconsistentTileData)
        );
        t.data_size_needed = 4 * 8;
        assert!(opj_alloc_tile_component_data(&mut t));
        assert_eq!(tilecomp_encode_samples(&mut t).unwrap().len(), 8);
        // Owned buffer smaller than the geometry.
        t.x1 = 5;
        assert_eq!(
            tilecomp_encode_samples(&mut t).err(),
            Some(TcdError::InconsistentTileData)
        );
    }

    /// The cached raw views (`tcd_image`, `tiles`) must stay valid when the
    /// owning storage is reborrowed mutably or the tcd is moved (they were
    /// invalidated under Stacked Borrows while the storage was a `Box`).
    #[test]
    fn raw_tile_views_survive_storage_reborrows() {
        let mut image = openjpeg::opj_image {
            numcomps: 1,
            comps_storage: vec![openjpeg::opj_image_comp::default()],
            ..Default::default()
        };
        let mut cp = j2k::opj_cp::default();
        let mut tcd = opj_tcd::create(false);
        tcd.init(&mut image, &mut cp, None);
        let tcd = tcd; // move the box
        let mut tcd = Box::new(*tcd); // and move the tcd itself
        tcd.tcd_image_storage
            .as_deref_mut()
            .unwrap()
            .tile_storage
            .as_deref_mut()
            .unwrap()
            .x0 = 7;
        unsafe {
            assert_eq!((*(*tcd.tcd_image).tiles).x0, 7);
            (*(*tcd.tcd_image).tiles).x1 = 9;
        }
        let tile = tcd
            .tcd_image_storage
            .as_deref_mut()
            .unwrap()
            .tile_storage
            .as_deref_mut()
            .unwrap();
        assert_eq!((tile.x0, tile.x1, tile.comps.len()), (7, 9, 1));
    }

    /// A fixed-allocation matrix that decreases from one layer to the next
    /// (public `cp_matrice`) must not produce a wrapped pass count, and a layer
    /// never claims more passes than the code-block has.
    #[test]
    fn makelayer_fixed_clamps_pass_counts() {
        let mut image = openjpeg::opj_image {
            numcomps: 1,
            comps_storage: vec![openjpeg::opj_image_comp {
                prec: 8,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut cp = j2k::opj_cp {
            tcps_storage: vec![j2k::opj_tcp::default()],
            ..Default::default()
        };
        cp.tcps_storage[0].numlayers = 2;
        // Layer 0: 16 (-> 8 bit-planes at prec 8), layer 1: 0 (decreasing).
        cp.m_specific_param.m_enc.m_matrice_storage = vec![16, 16, 16, 0, 0, 0];
        let mut tcd = opj_tcd::create(false);
        tcd.init(&mut image, &mut cp, None);
        tcd.tcp = cp.tcps_storage.as_mut_ptr();

        let mut cblk = opj_tcd_cblk_enc {
            x1: 4,
            y1: 4,
            numbps: 8,
            totalpasses: 4,
            ..Default::default()
        };
        opj_tcd_code_block_enc_allocate(&mut cblk);
        opj_tcd_code_block_enc_allocate_data(&mut cblk);
        for (i, p) in cblk.passes_storage.iter_mut().take(4).enumerate() {
            p.rate = 10 * (i as u32 + 1);
        }
        let mut prc = opj_tcd_precinct {
            x1: 4,
            y1: 4,
            cw: 1,
            ch: 1,
            cblks_enc_storage: vec![cblk],
            ..Default::default()
        };
        prc.cblks = TcdCblks::Enc(prc.cblks_enc_storage.as_mut_ptr());
        let mut res = opj_tcd_resolution {
            x1: 4,
            y1: 4,
            pw: 1,
            ph: 1,
            numbands: 1,
            ..Default::default()
        };
        res.bands = vec![opj_tcd_band {
            x1: 4,
            y1: 4,
            precincts_storage: vec![prc],
            ..Default::default()
        }];
        {
            let tile = tcd
                .tcd_image_storage
                .as_deref_mut()
                .unwrap()
                .tile_storage
                .as_deref_mut()
                .unwrap();
            tile.comps[0].numresolutions = 1;
            tile.comps[0].resolutions_storage = vec![res];
        }

        tcd.rateallocate_fixed();

        let tile = tcd
            .tcd_image_storage
            .as_deref()
            .unwrap()
            .tile_storage
            .as_deref()
            .unwrap();
        let cblk = &tile.comps[0].resolutions_storage[0].bands[0].precincts_storage[0]
            .cblks_enc_storage[0];
        assert_eq!(cblk.layers_storage[0].numpasses, 4);
        assert_eq!(cblk.layers_storage[0].len, 40);
        assert_eq!(cblk.layers_storage[1].numpasses, 0);
        assert_eq!(cblk.numpassesinlayers, 4);
    }

    /// `opj_tcd_init` must take `tp_pos` from the encoder parameters (C:
    /// `p_cp->m_specific_param.m_enc.m_tp_pos`). With 0, tile-part splitting on
    /// a flag that is not the first progression letter (LRCP + 'R') produced
    /// duplicated tile-parts and the encode failed.
    #[test]
    fn tile_parts_split_on_non_leading_progression_letter() {
        use super::super::image;
        let (w, h) = (16u32, 16u32);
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
        let expected: Vec<i32> = (0..w * h).map(|i| ((i * 37) % 256) as i32).collect();
        img.comps_storage[0].data_storage = expected.clone();
        let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k).unwrap();
        let mut params = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut params);
        params.numresolution = 3;
        params.prog_order = openjpeg::opj_prog_order::Lrcp;
        params.tcp_numlayers = 2;
        params.tcp_rates[0] = 4.0;
        params.tcp_rates[1] = 0.0;
        params.cp_disto_alloc = true;
        params.tp_on = 1;
        params.tp_flag = b'R' as i8;
        openjpeg::opj_setup_encoder(&mut codec, &mut params, &img).unwrap();
        let mut stream = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut stream).unwrap();
        openjpeg::opj_encode(&mut codec, &mut stream).expect("tile-part encode");
        openjpeg::opj_end_compress(&mut codec, &mut stream).unwrap();
        let data = stream.into_inner();
        let decoded = crate::Decoder::new()
            .format(crate::Format::J2k)
            .decode(&data)
            .expect("decode tile-part stream");
        assert_eq!(decoded.components[0].data, expected);
    }

    #[test]
    fn enc_cblk_data_pointer_invariant() {
        let mut c = opj_tcd_cblk_enc {
            x1: 4,
            y1: 4,
            ..Default::default()
        };
        opj_tcd_code_block_enc_allocate_data(&mut c);
        assert_eq!(c.data_size, 74 + 64);
        assert_eq!(c.data_storage.len(), 74 + 64 + 1);
        assert_eq!(c.data, c.data_storage.as_mut_ptr().wrapping_add(1));
        // A clone shares the stale pointer; reallocation restores it.
        let mut d = c.clone();
        opj_tcd_code_block_enc_allocate_data(&mut d);
        assert_eq!(d.data, d.data_storage.as_mut_ptr().wrapping_add(1));
        // Inverted extents do not wrap into a huge size.
        let mut e = opj_tcd_cblk_enc {
            x0: 5,
            x1: 1,
            y1: 3,
            ..Default::default()
        };
        opj_tcd_code_block_enc_allocate_data(&mut e);
        assert_eq!(e.data_size, 74);
    }
}

