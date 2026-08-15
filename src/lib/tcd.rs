//! Tile coder/decoder: drives DWT, quantization, and tier-1/tier-2 per tile.
//!
//! Translated from the OpenJPEG core module `tcd`.

use super::{dwt, event, j2k, mct, openjpeg, opj_includes, t1, t2, tgt, thread};
use core::mem::size_of;
use core::ptr;
use std::ptr::NonNull;

// Translation scaffold for OpenJPEG core module `tcd`.

const OPJ_J2K_DEFAULT_NB_SEGS: u32 = 10;
const J2K_CCP_CBLKSTY_PTERM: u32 = 0x10;
const OPJ_PROFILE_CINEMA_2K: u16 = 0x0003;
const OPJ_PROFILE_CINEMA_S4K: u16 = 0x0006;
const OPJ_PROFILE_IMF_2K: u16 = 0x0400;
const OPJ_PROFILE_IMF_8K_R: u16 = 0x0900;

/// Errors returned by tile coder encode/decode operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TcdError {
    TileDataSizeMismatch { expected: usize, actual: usize },
    DecodedTileSizeOverflow,
    DecodedTileDataTooSmall { required: u32, actual: usize },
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
    // KEPT: borrowed view into the owning code-block's `data` buffer; no
    // `_storage` sibling of its own.
    pub data: *mut u8,
}

/// Encoder-side code-block state, pass table, and compressed bytes.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_cblk_enc {
    // KEPT: aliases `data_storage[1..]` (leading byte reserved), and the `data`
    // field name collides across several structs, so it is not part of the
    // mechanical `_storage` rewrite; `opj_tcd_layer.data` points back into it.
    pub data: *mut u8,
    pub data_storage: Vec<u8>,
    pub layers_storage: Vec<opj_tcd_layer>,
    pub passes_storage: Vec<opj_tcd_pass>,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub numbps: u32,
    pub numlenbits: u32,
    pub data_size: u32,
    pub numpasses: u32,
    pub numpassesinlayers: u32,
    pub totalpasses: u32,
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
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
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
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub cw: u32,
    pub ch: u32,
    pub cblks: TcdCblks,
    pub cblks_enc_storage: Vec<opj_tcd_cblk_enc>,
    pub cblks_dec_storage: Vec<opj_tcd_cblk_dec>,
    pub block_size: u32,
    pub incltree: Option<Box<tgt::TgtTree>>,
    pub imsbtree: Option<Box<tgt::TgtTree>>,
}

/// Subband bounds, quantization step, and precinct table.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_band {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub bandno: u32,
    pub precincts_storage: Vec<opj_tcd_precinct>,
    pub precincts_data_size: u32,
    pub numbps: i32,
    pub stepsize: f32,
}

/// Resolution level geometry and subband array for one tile component.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_resolution {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub pw: u32,
    pub ph: u32,
    pub numbands: u32,
    pub bands: [opj_tcd_band; 3],
    pub win_x0: u32,
    pub win_y0: u32,
    pub win_x1: u32,
    pub win_y1: u32,
}

/// Tile-component sample buffer and resolution hierarchy.
#[derive(Clone, Debug, Default)]
pub struct opj_tcd_tilecomp {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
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
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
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

/// Tile coder image wrapper holding the active tile array.
#[derive(Debug, Default)]
pub struct opj_tcd_image {
    pub tiles: *mut opj_tcd_tile,
    /// Owned storage backing the transitional raw `tiles` view.
    pub tile_storage: Option<Box<opj_tcd_tile>>,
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
    pub tcd_image_storage: Option<Box<opj_tcd_image>>,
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
        let mut tcd = opj_tcd::default();
        tcd.m_is_decoder = p_is_decoder;
        tcd.tcd_image_storage = Some(Box::new(opj_tcd_image::default()));
        tcd.tcd_image = tcd
            .tcd_image_storage
            .as_deref_mut()
            .map_or(ptr::null_mut(), |image| image as *mut opj_tcd_image);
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
    /// # Safety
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
                                let data = cblk.data;
                                let layer = &mut cblk.layers_storage[layno];
                                layer.len = rate;
                                layer.data = data;
                                layer.disto = disto;
                            } else {
                                let rate = cblk.passes_storage[(n - 1) as usize].rate;
                                let disto = cblk.passes_storage[(n - 1) as usize].distortiondec;
                                let prev_rate =
                                    cblk.passes_storage[(numpassesinlayers - 1) as usize].rate;
                                let prev_disto = cblk.passes_storage
                                    [(numpassesinlayers - 1) as usize]
                                    .distortiondec;
                                // `cblk.data` is a raw view of `cblk.data_storage`; offset it to the
                                // start of this layer's byte range.
                                let data = unsafe { cblk.data.add(prev_rate as usize) };
                                let layer = &mut cblk.layers_storage[layno];
                                layer.len = rate - prev_rate;
                                layer.data = data;
                                layer.disto = disto - prev_disto;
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
        unsafe {
            let tcd_tile = (*self.tcd_image).tiles;
            let tcd_tcp = self.tcp;
            let cp = self.cp;
            let matrice_ptr = (*cp).m_specific_param.m_enc.m_matrice as *const i32;

            let mut compno = 0;
            while compno < (*tcd_tile).numcomps {
                let tilec = (*tcd_tile).comps.as_mut_ptr().add(compno as usize);
                let img_comp = (*self.image).comps_storage.as_ptr().add(compno as usize);
                let mut matrice = [[[0i32; 3]; 33]; 100];

                let mut i = 0;
                while i < (*tcd_tcp).numlayers {
                    let mut j = 0;
                    while j < (*tilec).numresolutions {
                        let mut k = 0;
                        while k < 3 {
                            let idx = (i * (*tilec).numresolutions * 3 + j * 3 + k) as usize;
                            matrice[i as usize][j as usize][k as usize] =
                                ((*matrice_ptr.add(idx) as f32) * ((*img_comp).prec as f32 / 16.0))
                                    as i32;
                            k += 1;
                        }
                        j += 1;
                    }
                    i += 1;
                }

                let mut resno = 0;
                while resno < (*tilec).numresolutions {
                    let res = (*tilec)
                        .resolutions_storage
                        .as_mut_ptr()
                        .add(resno as usize);
                    let mut bandno = 0;
                    while bandno < (*res).numbands {
                        let band = (*res).bands.as_mut_ptr().add(bandno as usize);
                        if opj_tcd_is_band_empty(&*band) {
                            bandno += 1;
                            continue;
                        }
                        let mut precno = 0;
                        while precno < (*res).pw * (*res).ph {
                            let prc = (*band).precincts_storage.as_mut_ptr().add(precno as usize);
                            let mut cblkno = 0;
                            while cblkno < (*prc).cw * (*prc).ch {
                                let cblk = match (*prc).cblks {
                                    TcdCblks::Enc(cblks) => cblks.add(cblkno as usize),
                                    _ => ptr::null_mut(),
                                };
                                let layer = (*cblk).layers_storage.as_mut_ptr().add(layno as usize);
                                let imsb = (*img_comp).prec as i32 - (*cblk).numbps as i32;
                                let value;

                                if layno == 0 {
                                    let mut v =
                                        matrice[layno as usize][resno as usize][bandno as usize];
                                    if imsb >= v {
                                        v = 0;
                                    } else {
                                        v -= imsb;
                                    }
                                    value = v;
                                } else {
                                    let prev = matrice[(layno - 1) as usize][resno as usize]
                                        [bandno as usize];
                                    let mut v = matrice[layno as usize][resno as usize]
                                        [bandno as usize]
                                        - prev;
                                    if imsb >= prev {
                                        v -= imsb - prev;
                                        if v < 0 {
                                            v = 0;
                                        }
                                    }
                                    value = v;
                                }

                                if layno == 0 {
                                    (*cblk).numpassesinlayers = 0;
                                }

                                let n = if (*cblk).numpassesinlayers == 0 {
                                    if value != 0 {
                                        3 * value as u32 - 2 + (*cblk).numpassesinlayers
                                    } else {
                                        (*cblk).numpassesinlayers
                                    }
                                } else {
                                    3 * value as u32 + (*cblk).numpassesinlayers
                                };

                                (*layer).numpasses = n - (*cblk).numpassesinlayers;
                                if (*layer).numpasses == 0 {
                                    cblkno += 1;
                                    continue;
                                }

                                if (*cblk).numpassesinlayers == 0 {
                                    (*layer).len = (*(*cblk)
                                        .passes_storage
                                        .as_mut_ptr()
                                        .add((n - 1) as usize))
                                    .rate;
                                    (*layer).data = (*cblk).data;
                                } else {
                                    let pass =
                                        (*cblk).passes_storage.as_mut_ptr().add((n - 1) as usize);
                                    let prev = (*cblk)
                                        .passes_storage
                                        .as_mut_ptr()
                                        .add(((*cblk).numpassesinlayers - 1) as usize);
                                    (*layer).len = (*pass).rate - (*prev).rate;
                                    (*layer).data = (*cblk).data.add((*prev).rate as usize);
                                }

                                if final_ {
                                    (*cblk).numpassesinlayers = n;
                                }
                                cblkno += 1;
                            }
                            precno += 1;
                        }
                        bandno += 1;
                    }
                    resno += 1;
                }
                compno += 1;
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
        let k = 1.0f64;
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
                let max_sample = (1u64 << precs[compno]) as f64 - 1.0;
                max_se += (max_sample * max_sample) * comp_numpix as f64;
            }
            tile.numpix = tile_numpix;
        }

        let cstr_info_raw: *mut openjpeg::opj_codestream_info = cstr_info
            .as_deref_mut()
            .map_or(ptr::null_mut(), |cstr_info| cstr_info as *mut _);

        // cstr_info.tile is an externally-managed raw array (only touched when the
        // caller requested codestream info — not exercised by the gates).
        if let Some(cstr_info) = cstr_info.as_deref_mut() {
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
            let goodthresh;
            let mut stable_thresh = 0.0f64;
            let distotile = self
                .tcd_image_storage
                .as_deref()
                .unwrap()
                .tile_storage
                .as_deref()
                .unwrap()
                .distotile;
            let distotarget =
                distotile - ((k * max_se) / 10.0f64.powf(distoratio[layno as usize] as f64 / 10.0));

            let is_rd = alloc_strategy == j2k::QualityLayerAllocationStrategy::RateDistortionRatio;
            let is_fd = alloc_strategy == j2k::QualityLayerAllocationStrategy::FixedDistortionRatio;

            if (is_rd && rates[layno as usize] > 0.0) || (is_fd && distoratio[layno as usize] > 0.0)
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

                goodthresh = if stable_thresh == 0.0 {
                    thresh
                } else {
                    stable_thresh
                };
            } else {
                goodthresh = -1.0;
            }

            if let Some(cstr_info) = cstr_info.as_deref_mut() {
                unsafe {
                    let tile_info = cstr_info.tile.add(tileno as usize);
                    *(*tile_info).thresh_storage.as_mut_ptr().add(layno as usize) = goodthresh;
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

            (*self.tcd_image).tile_storage = Some(Box::new(opj_tcd_tile::default()));
            (*self.tcd_image).tiles = (*self.tcd_image)
                .tile_storage
                .as_deref_mut()
                .map_or(ptr::null_mut(), |tile| tile as *mut opj_tcd_tile);

            (*(*self.tcd_image).tiles).comps =
                vec![opj_tcd_tilecomp::default(); p_image.numcomps as usize];
            (*(*self.tcd_image).tiles).numcomps = p_image.numcomps;
            self.tp_pos = 0;
            self.thread_pool = p_tp.map(NonNull::from);
        }
    }
}

/// Original C function: `opj_alloc_tile_component_data` (openjpeg/src/lib/openjp2/tcd.c:760).
pub fn opj_alloc_tile_component_data(l_tilec: &mut opj_tcd_tilecomp) {
    if l_tilec.data.is_null() || l_tilec.data_size_needed > l_tilec.data_size {
        let sample_count = l_tilec.data_size_needed / size_of::<i32>();
        l_tilec.data_storage = vec![0; sample_count];
        l_tilec.data = if l_tilec.data_storage.is_empty() {
            ptr::null_mut()
        } else {
            l_tilec.data_storage.as_mut_ptr()
        };
        l_tilec.data_size = l_tilec.data_size_needed;
        l_tilec.owns_data = true;
    }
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
            let l_tcp = (*l_cp).tcps.add(p_tile_no as usize);
            let l_tile = (*self.tcd_image).tiles;
            let mut l_tccp = (*l_tcp).tccps;
            let mut l_tilec = (*l_tile).comps.as_mut_ptr();
            let l_image = self.image;
            let mut l_image_comp = (*l_image).comps_storage.as_mut_ptr();
            let p = p_tile_no % (*l_cp).tw;
            let q = p_tile_no / (*l_cp).tw;

            let l_tx0 = (*l_cp).tx0 + p * (*l_cp).tdx;
            (*l_tile).x0 = l_tx0.max((*l_image).x0) as i32;
            (*l_tile).x1 = l_tx0.saturating_add((*l_cp).tdx).min((*l_image).x1) as i32;
            if (*l_tile).x0 < 0 || (*l_tile).x1 <= (*l_tile).x0 {
                manager.emit(
                    event::EventKind::Error,
                    "Tile X coordinates are not supported",
                );
                return false;
            }

            let l_ty0 = (*l_cp).ty0 + q * (*l_cp).tdy;
            (*l_tile).y0 = l_ty0.max((*l_image).y0) as i32;
            (*l_tile).y1 = l_ty0.saturating_add((*l_cp).tdy).min((*l_image).y1) as i32;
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
                (*l_image_comp).resno_decoded = 0;
                (*l_tilec).x0 = ((i64::from((*l_tile).x0) + i64::from((*l_image_comp).dx) - 1)
                    / i64::from((*l_image_comp).dx)) as i32;
                (*l_tilec).y0 = ((i64::from((*l_tile).y0) + i64::from((*l_image_comp).dy) - 1)
                    / i64::from((*l_image_comp).dy)) as i32;
                (*l_tilec).x1 = ((i64::from((*l_tile).x1) + i64::from((*l_image_comp).dx) - 1)
                    / i64::from((*l_image_comp).dx)) as i32;
                (*l_tilec).y1 = ((i64::from((*l_tile).y1) + i64::from((*l_image_comp).dy) - 1)
                    / i64::from((*l_image_comp).dy)) as i32;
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
                let mut l_step_size = (*l_tccp).stepsizes;

                let mut resno = 0;
                while resno < (*l_tilec).numresolutions {
                    let mut l_x0b;
                    let mut l_y0b;
                    l_level_no -= 1;
                    let level_scale = 1i64 << l_level_no;
                    (*l_res).x0 =
                        ((i64::from((*l_tilec).x0) + level_scale - 1) >> l_level_no) as i32;
                    (*l_res).y0 =
                        ((i64::from((*l_tilec).y0) + level_scale - 1) >> l_level_no) as i32;
                    (*l_res).x1 =
                        ((i64::from((*l_tilec).x1) + level_scale - 1) >> l_level_no) as i32;
                    (*l_res).y1 =
                        ((i64::from((*l_tilec).y1) + level_scale - 1) >> l_level_no) as i32;

                    let l_pdx = *((*l_tccp).prcw).add(resno as usize);
                    let l_pdy = *((*l_tccp).prch).add(resno as usize);
                    let l_tl_prc_x_start = ((*l_res).x0 >> l_pdx) << l_pdx;
                    let l_tl_prc_y_start = ((*l_res).y0 >> l_pdy) << l_pdy;
                    let precinct_scale_x = 1i64 << l_pdx;
                    let tmp_x = (((i64::from((*l_res).x1) + precinct_scale_x - 1) >> l_pdx) as u32)
                        << l_pdx;
                    if tmp_x > i32::MAX as u32 {
                        manager.emit(event::EventKind::Error, "Integer overflow");
                        return false;
                    }
                    let l_br_prc_x_end = tmp_x as i32;
                    let precinct_scale_y = 1i64 << l_pdy;
                    let tmp_y = (((i64::from((*l_res).y1) + precinct_scale_y - 1) >> l_pdy) as u32)
                        << l_pdy;
                    if tmp_y > i32::MAX as u32 {
                        manager.emit(event::EventKind::Error, "Integer overflow");
                        return false;
                    }
                    let l_br_prc_y_end = tmp_y as i32;

                    (*l_res).pw = if (*l_res).x0 == (*l_res).x1 {
                        0
                    } else {
                        ((l_br_prc_x_end - l_tl_prc_x_start) >> l_pdx) as u32
                    };
                    (*l_res).ph = if (*l_res).y0 == (*l_res).y1 {
                        0
                    } else {
                        ((l_br_prc_y_end - l_tl_prc_y_start) >> l_pdy) as u32
                    };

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

                    let (tlcbgxstart, tlcbgystart, cbgwidthexpn, cbgheightexpn) = if resno == 0 {
                        (*l_res).numbands = 1;
                        (l_tl_prc_x_start, l_tl_prc_y_start, l_pdx, l_pdy)
                    } else {
                        (*l_res).numbands = 3;
                        (
                            ((i64::from(l_tl_prc_x_start) + 1) >> 1) as i32,
                            ((i64::from(l_tl_prc_y_start) + 1) >> 1) as i32,
                            l_pdx - 1,
                            l_pdy - 1,
                        )
                    };

                    let cblkwidthexpn = (*l_tccp).cblkw.min(cbgwidthexpn);
                    let cblkheightexpn = (*l_tccp).cblkh.min(cbgheightexpn);
                    let mut l_band = (*l_res).bands.as_mut_ptr();

                    let mut bandno = 0;
                    while bandno < (*l_res).numbands {
                        if resno == 0 {
                            (*l_band).bandno = 0;
                            (*l_band).x0 =
                                ((i64::from((*l_tilec).x0) + level_scale - 1) >> l_level_no) as i32;
                            (*l_band).y0 =
                                ((i64::from((*l_tilec).y0) + level_scale - 1) >> l_level_no) as i32;
                            (*l_band).x1 =
                                ((i64::from((*l_tilec).x1) + level_scale - 1) >> l_level_no) as i32;
                            (*l_band).y1 =
                                ((i64::from((*l_tilec).y1) + level_scale - 1) >> l_level_no) as i32;
                        } else {
                            (*l_band).bandno = bandno + 1;
                            l_x0b = ((*l_band).bandno & 1) as i32;
                            l_y0b = ((*l_band).bandno >> 1) as i32;
                            let band_shift = l_level_no + 1;
                            let band_scale = 1i64 << band_shift;
                            (*l_band).x0 = (((*l_tilec).x0 as i64 - ((l_x0b as i64) << l_level_no)
                                + band_scale
                                - 1)
                                >> band_shift) as i32;
                            (*l_band).y0 = (((*l_tilec).y0 as i64 - ((l_y0b as i64) << l_level_no)
                                + band_scale
                                - 1)
                                >> band_shift) as i32;
                            (*l_band).x1 = (((*l_tilec).x1 as i64 - ((l_x0b as i64) << l_level_no)
                                + band_scale
                                - 1)
                                >> band_shift) as i32;
                            (*l_band).y1 = (((*l_tilec).y1 as i64 - ((l_y0b as i64) << l_level_no)
                                + band_scale
                                - 1)
                                >> band_shift) as i32;
                        }

                        if is_encoder && opj_tcd_is_band_empty(&*l_band) {
                            l_band = l_band.add(1);
                            l_step_size = l_step_size.add(1);
                            bandno += 1;
                            continue;
                        }

                        let log2_gain = if !is_encoder && (*l_tccp).qmfbid == 0 {
                            0
                        } else if (*l_band).bandno == 0 {
                            0
                        } else if (*l_band).bandno == 3 {
                            2
                        } else {
                            1
                        };
                        let rb = (*l_image_comp).prec as i32 + log2_gain;
                        (*l_band).stepsize = ((1.0 + (*l_step_size).mant as f64 / 2048.0)
                            * 2.0f64.powi(rb - (*l_step_size).expn))
                            as f32;
                        (*l_band).numbps = (*l_step_size).expn + (*l_tccp).numgbits as i32 - 1;

                        if (*l_band).precincts_storage.len() < l_nb_precincts as usize {
                            (*l_band)
                                .precincts_storage
                                .resize(l_nb_precincts as usize, opj_tcd_precinct::default());
                            (*l_band).precincts_data_size = ((*l_band).precincts_storage.len())
                                .wrapping_mul(size_of::<opj_tcd_precinct>())
                                as u32;
                        }
                        let mut l_current_precinct = (*l_band).precincts_storage.as_mut_ptr();
                        let mut precno = 0;
                        while precno < l_nb_precincts {
                            let cbgxstart =
                                tlcbgxstart + (precno % (*l_res).pw) as i32 * (1 << cbgwidthexpn);
                            let cbgystart =
                                tlcbgystart + (precno / (*l_res).pw) as i32 * (1 << cbgheightexpn);
                            let cbgxend = cbgxstart + (1 << cbgwidthexpn);
                            let cbgyend = cbgystart + (1 << cbgheightexpn);

                            (*l_current_precinct).x0 = cbgxstart.max((*l_band).x0);
                            (*l_current_precinct).y0 = cbgystart.max((*l_band).y0);
                            (*l_current_precinct).x1 = cbgxend.min((*l_band).x1);
                            (*l_current_precinct).y1 = cbgyend.min((*l_band).y1);

                            let tlcblkxstart =
                                ((*l_current_precinct).x0 >> cblkwidthexpn) << cblkwidthexpn;
                            let tlcblkystart =
                                ((*l_current_precinct).y0 >> cblkheightexpn) << cblkheightexpn;
                            let cblk_width_scale = 1i64 << cblkwidthexpn;
                            let cblk_height_scale = 1i64 << cblkheightexpn;
                            let brcblkxend =
                                (((i64::from((*l_current_precinct).x1) + cblk_width_scale - 1)
                                    >> cblkwidthexpn) as i32)
                                    << cblkwidthexpn;
                            let brcblkyend =
                                (((i64::from((*l_current_precinct).y1) + cblk_height_scale - 1)
                                    >> cblkheightexpn) as i32)
                                    << cblkheightexpn;

                            (*l_current_precinct).cw =
                                ((brcblkxend - tlcblkxstart) >> cblkwidthexpn) as u32;
                            (*l_current_precinct).ch =
                                ((brcblkyend - tlcblkystart) >> cblkheightexpn) as u32;
                            let l_nb_code_blocks =
                                (*l_current_precinct).cw * (*l_current_precinct).ch;
                            if u32::MAX / (sizeof_block as u32) < l_nb_code_blocks {
                                manager.emit(
                                    event::EventKind::Error,
                                    "Size of code block data exceeds system limits",
                                );
                                return false;
                            }
                            if is_encoder {
                                if (*l_current_precinct).cblks_enc_storage.len()
                                    < l_nb_code_blocks as usize
                                {
                                    (*l_current_precinct).cblks_enc_storage.resize(
                                        l_nb_code_blocks as usize,
                                        opj_tcd_cblk_enc::default(),
                                    );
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
                                    (*l_current_precinct).cblks_dec_storage.resize(
                                        l_nb_code_blocks as usize,
                                        opj_tcd_cblk_dec::default(),
                                    );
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
                                    + (cblkno % (*l_current_precinct).cw) as i32
                                        * (1 << cblkwidthexpn);
                                let cblkystart = tlcblkystart
                                    + (cblkno / (*l_current_precinct).cw) as i32
                                        * (1 << cblkheightexpn);
                                let cblkxend = cblkxstart + (1 << cblkwidthexpn);
                                let cblkyend = cblkystart + (1 << cblkheightexpn);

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
                                }
                                cblkno += 1;
                            }

                            l_current_precinct = l_current_precinct.add(1);
                            precno += 1;
                        }

                        l_band = l_band.add(1);
                        l_step_size = l_step_size.add(1);
                        bandno += 1;
                    }

                    l_res = l_res.add(1);
                    resno += 1;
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
pub fn opj_tcd_code_block_enc_allocate_data(p_code_block: &mut opj_tcd_cblk_enc) {
    let l_data_size = 74u32
        + ((p_code_block.x1 - p_code_block.x0)
            * (p_code_block.y1 - p_code_block.y0)
            * size_of::<u32>() as i32) as u32;

    if l_data_size > p_code_block.data_size {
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
    /// # Safety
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
        let image_components = &image.comps_storage[..image.numcomps as usize];

        for (l_img_comp, l_tile_comp) in image_components.iter().zip(tile.comps.iter()) {
            let mut l_size_comp = l_img_comp.prec >> 3;
            let l_remaining = l_img_comp.prec & 7;

            if l_remaining != 0 {
                l_size_comp += 1;
            }

            if l_size_comp == 3 {
                l_size_comp = 4;
            }

            let l_res = &l_tile_comp.resolutions_storage
                [(l_tile_comp.minimum_num_resolutions - 1) as usize];
            let (w, h) = if take_into_account_partial_decoding && !self.whole_tile_decoding {
                (l_res.win_x1 - l_res.win_x0, l_res.win_y1 - l_res.win_y0)
            } else {
                ((l_res.x1 - l_res.x0) as u32, (l_res.y1 - l_res.y0) as u32)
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
                self.tcd_tileno = p_tile_no;
                self.tcp = (*self.cp).tcps.add(p_tile_no as usize);

                self.dc_level_shift_encode();
                if self.mct_encode().is_err() {
                    return Err(TcdError::MctEncodeFailed);
                }
                if self.dwt_encode().is_err() {
                    return Err(TcdError::DwtEncodeFailed);
                }
                if self.t1_encode().is_err() {
                    return Err(TcdError::T1EncodeFailed);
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
            self.tcd_tileno = p_tile_no;
            self.tcp = (*self.cp).tcps.add(p_tile_no as usize);
            self.win_x0 = win_x0;
            self.win_y0 = win_y0;
            self.win_x1 = win_x1;
            self.win_y1 = win_y1;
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

            let mut compno = 0;
            while compno < (*self.image).numcomps {
                if !self.used_component.is_empty() && !self.used_component[compno as usize] {
                    compno += 1;
                    continue;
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
                    let l_res = (*tilec)
                        .resolutions_storage
                        .as_mut_ptr()
                        .add(((*tilec).minimum_num_resolutions - 1) as usize);
                    if !self.used_component.is_empty() && !self.used_component[compno as usize] {
                        compno += 1;
                        continue;
                    }
                    let res_w = ((*l_res).x1 - (*l_res).x0) as usize;
                    let res_h = ((*l_res).y1 - (*l_res).y0) as usize;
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
                    opj_alloc_tile_component_data(&mut *tilec);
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
                    let res = (*tilec)
                        .resolutions_storage
                        .as_mut_ptr()
                        .add((*image_comp).resno_decoded as usize);
                    let w = ((*res).win_x1 - (*res).win_x0) as usize;
                    let h = ((*res).win_y1 - (*res).win_y0) as usize;

                    (*tilec).data_win_storage.clear();
                    (*tilec).data_win = ptr::null_mut();

                    if !self.used_component.is_empty() && !self.used_component[compno as usize] {
                        compno += 1;
                        continue;
                    }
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
                        (*tilec).data_win_storage = vec![0; l_data_size];
                        (*tilec).data_win = (*tilec).data_win_storage.as_mut_ptr();
                    }
                    compno += 1;
                }
            }

            if self.dwt_decode().is_err() {
                return Err(TcdError::DwtDecodeFailed);
            }
            if !self.mct_decode(p_manager) {
                return Err(TcdError::MctDecodeFailed);
            }
            self.dc_level_shift_decode();

            Ok(())
        }
    }

    /// Original C function: `opj_tcd_update_tile_data` (openjpeg/src/lib/openjp2/tcd.c:1799).
    ///
    /// # Safety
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
        let image_components = &image.comps_storage[..image.numcomps as usize];
        let whole = self.whole_tile_decoding;
        let mut dest_offset = 0usize;

        for (l_img_comp, l_tilec) in image_components.iter().zip(tile.comps.iter()) {
            let mut l_size_comp = l_img_comp.prec >> 3;
            let l_remaining = l_img_comp.prec & 7;
            let l_res = &l_tilec.resolutions_storage[l_img_comp.resno_decoded as usize];
            // On decode `data`/`data_win` are the cached ptrs of the *_storage siblings.
            let (l_width, l_height, l_stride, src): (u32, u32, u32, &[i32]) = if whole {
                let l_width = (l_res.x1 - l_res.x0) as u32;
                let l_height = (l_res.y1 - l_res.y0) as u32;
                let full_res =
                    &l_tilec.resolutions_storage[(l_tilec.minimum_num_resolutions - 1) as usize];
                (
                    l_width,
                    l_height,
                    (full_res.x1 - full_res.x0) as u32 - l_width,
                    &l_tilec.data_storage,
                )
            } else {
                (
                    l_res.win_x1 - l_res.win_x0,
                    l_res.win_y1 - l_res.win_y0,
                    0,
                    &l_tilec.data_win_storage,
                )
            };

            if l_remaining != 0 {
                l_size_comp += 1;
            }
            if l_size_comp == 3 {
                l_size_comp = 4;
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
        unsafe {
            let l_tile = (*self.tcd_image).tiles;
            let mut l_tile_comp = (*l_tile).comps.as_mut_ptr();
            let mut l_tccp = (*self.tcp).tccps;
            let mut decode_ok = true;
            let mut check_pterm = false;
            let p_manager_mutex = thread::RustMutex::default();
            let p_manager_mutex_handle = Some(NonNull::from(&p_manager_mutex));

            if (*self.tcp).num_layers_to_decode == (*self.tcp).numlayers
                && ((*l_tccp).cblksty & J2K_CCP_CBLKSTY_PTERM) != 0
            {
                check_pterm = true;
            }

            let mut compno = 0;
            while compno < (*l_tile).numcomps {
                if !self.used_component.is_empty() && !self.used_component[compno as usize] {
                    l_tile_comp = l_tile_comp.add(1);
                    l_tccp = l_tccp.add(1);
                    compno += 1;
                    continue;
                }

                t1::opj_t1_decode_cblks(
                    self,
                    &mut decode_ok,
                    compno,
                    (*l_tccp).cblksty,
                    (*l_tccp).roishift,
                    (*l_tccp).qmfbid,
                    &mut *p_manager,
                    p_manager_mutex_handle,
                    check_pterm,
                );
                if !decode_ok {
                    break;
                }

                l_tile_comp = l_tile_comp.add(1);
                l_tccp = l_tccp.add(1);
                compno += 1;
            }

            thread::opj_thread_pool_wait_completion(self.thread_pool.map(|tp| tp.as_ref()), 0);
            if decode_ok {
                Ok(())
            } else {
                Err(TcdError::T1DecodeFailed)
            }
        }
    }

    /// Original C function: `opj_tcd_dwt_decode` (openjpeg/src/lib/openjp2/tcd.c:2083).
    ///
    /// # Safety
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
            let qmfbid = unsafe {
                let tcp = &*tcp_ptr;
                tcp.tccps_storage[compno].qmfbid
            };
            let resno_decoded = unsafe {
                let image = &*image_ptr;
                image.comps_storage[compno].resno_decoded
            };
            let tilec = &mut tile.comps[compno];
            let res = if qmfbid == 1 {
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

/// Original C function: `opj_tcd_mct_decode` (openjpeg/src/lib/openjp2/tcd.c:2114).
/// Reinterpret an i32 sample buffer as `&mut [f32]` for the 9/7 (irreversible)
/// MCT path, which stores f32 bit-patterns in the i32 tile buffer (the C code
/// type-puns via `*(float*)`). Sound: i32 and f32 share size (4) and alignment,
/// every 32-bit pattern is a valid f32, and the exclusive borrow is preserved.
fn samples_as_f32_mut(data: &mut [i32]) -> &mut [f32] {
    let len = data.len();
    unsafe { core::slice::from_raw_parts_mut(data.as_mut_ptr().cast::<f32>(), len) }
}

impl opj_tcd {
    pub fn mct_decode(&mut self, p_manager: &mut dyn event::EventReporter) -> bool {
        let image_ptr = self.image;
        let tcp_ptr = self.tcp;
        let whole = self.whole_tile_decoding;
        // Safety: self.tcp / self.image are borrowed views into the live cp / caller
        // image; read the tcp scalars we need up front.
        let (mct, matrix_ptr, qmfbid) = unsafe {
            let tcp = &*tcp_ptr;
            (
                tcp.mct,
                tcp.m_mct_decoding_matrix,
                tcp.tccps_storage[0].qmfbid,
            )
        };
        let image = unsafe { &*image_ptr };
        let resno = |c: usize| image.comps_storage[c].resno_decoded;

        if mct == 0 || !self.used_component.is_empty() {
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

        // Sample count + cross-component dimension validation (all reads).
        let l_samples = if whole {
            let m0 = tile.comps[0].minimum_num_resolutions;
            let r0 = &tile.comps[0].resolutions_storage[(m0 - 1) as usize];
            let samples = (r0.x1 - r0.x0) as usize * (r0.y1 - r0.y0) as usize;
            if numcomps >= 3 {
                if m0 != tile.comps[1].minimum_num_resolutions
                    || m0 != tile.comps[2].minimum_num_resolutions
                {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Tiles don't all have the same dimension. Skip the MCT step.",
                    );
                    return false;
                }
                let r1 = &tile.comps[1].resolutions_storage[(m0 - 1) as usize];
                let r2 = &tile.comps[2].resolutions_storage[(m0 - 1) as usize];
                if resno(0) != resno(1)
                    || resno(0) != resno(2)
                    || (r1.x1 - r1.x0) as usize * (r1.y1 - r1.y0) as usize != samples
                    || (r2.x1 - r2.x0) as usize * (r2.y1 - r2.y0) as usize != samples
                {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Tiles don't all have the same dimension. Skip the MCT step.",
                    );
                    return false;
                }
            }
            samples
        } else {
            let r0 = &tile.comps[0].resolutions_storage[resno(0) as usize];
            let samples = (r0.win_x1 - r0.win_x0) as usize * (r0.win_y1 - r0.win_y0) as usize;
            if numcomps >= 3 {
                let r1 = &tile.comps[1].resolutions_storage[resno(1) as usize];
                let r2 = &tile.comps[2].resolutions_storage[resno(2) as usize];
                if resno(0) != resno(1)
                    || resno(0) != resno(2)
                    || (r1.win_x1 - r1.win_x0) as usize * (r1.win_y1 - r1.win_y0) as usize
                        != samples
                    || (r2.win_x1 - r2.win_x0) as usize * (r2.win_y1 - r2.win_y0) as usize
                        != samples
                {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Tiles don't all have the same dimension. Skip the MCT step.",
                    );
                    return false;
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

        if numcomps >= 3 {
            if mct == 2 {
                if matrix_ptr.is_null() {
                    return true;
                }
                // Safety: m_mct_decoding_matrix is a borrowed numcomps*numcomps f32 matrix.
                let l_decoding_matrix = unsafe {
                    core::slice::from_raw_parts(matrix_ptr as *const f32, numcomps * numcomps)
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
                let mut it = tile.comps.iter_mut();
                let c0 = it.next().unwrap();
                let c1 = it.next().unwrap();
                let c2 = it.next().unwrap();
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
    /// # Safety
    ///
    /// `p_tcd` must contain valid TCP/TCD/image pointers, and each decoded tile
    /// component data/data-window buffer must be writable for the selected decode
    /// geometry.
    pub fn dc_level_shift_decode(&mut self) {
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
                let c = &tcp.tccps_storage[compno];
                (c.qmfbid, c.m_dc_level_shift)
            };
            let (resno_decoded, sgnd, prec) = unsafe {
                let image = &*image_ptr;
                let ic = &image.comps_storage[compno];
                (ic.resno_decoded, ic.sgnd, ic.prec)
            };

            // Compute geometry from the resolutions (immutable) before the mutable
            // sample-buffer borrow; `use_win` selects data_win vs data (both are cached
            // as_mut_ptr()s of their *_storage siblings on the decode path).
            let l_res = &l_tile_comp.resolutions_storage[resno_decoded as usize];
            let (l_width, l_height, l_stride, use_win) = if !whole {
                (
                    l_res.win_x1 - l_res.win_x0,
                    l_res.win_y1 - l_res.win_y0,
                    0u32,
                    true,
                )
            } else {
                let full_res = &l_tile_comp.resolutions_storage
                    [(l_tile_comp.minimum_num_resolutions - 1) as usize];
                let width = (l_res.x1 - l_res.x0) as u32;
                (
                    width,
                    (l_res.y1 - l_res.y0) as u32,
                    (full_res.x1 - full_res.x0) as u32 - width,
                    false,
                )
            };

            let (l_min, l_max) = if sgnd != 0 {
                (-(1i32 << (prec - 1)), (1i32 << (prec - 1)) - 1)
            } else {
                (0, ((1u32 << prec) - 1) as i32)
            };

            if l_width != 0 && l_height != 0 {
                let data = if use_win {
                    &mut l_tile_comp.data_win_storage[..]
                } else {
                    &mut l_tile_comp.data_storage[..]
                };
                let w = l_width as usize;
                let row_stride = w + l_stride as usize;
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
    }

    /// Original C function: `opj_tcd_get_encoder_input_buffer_size` (openjpeg/src/lib/openjp2/tcd.c:2438).
    ///
    /// # Safety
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
        let image_components = &image.comps_storage[..image.numcomps as usize];

        for (l_img_comp, l_tilec) in image_components.iter().zip(tile.comps.iter()) {
            let mut l_size_comp = l_img_comp.prec >> 3;
            let l_remaining = l_img_comp.prec & 7;

            if l_remaining != 0 {
                l_size_comp += 1;
            }

            if l_size_comp == 3 {
                l_size_comp = 4;
            }

            l_data_size += l_size_comp as usize
                * ((l_tilec.x1 - l_tilec.x0) as usize * (l_tilec.y1 - l_tilec.y0) as usize);
        }

        l_data_size
    }

    /// Original C function: `opj_tcd_dc_level_shift_encode` (openjpeg/src/lib/openjp2/tcd.c:2469).
    ///
    /// # Safety
    ///
    /// `p_tcd` must contain valid TCP/TCD tile pointers, and each tile component's
    /// data buffer must be writable for its full tile sample count.
    pub fn dc_level_shift_encode(&mut self) {
        unsafe {
            let l_tile = (*self.tcd_image).tiles;
            let mut l_tile_comp = (*l_tile).comps.as_mut_ptr();
            let mut l_tccp = (*self.tcp).tccps;

            let mut compno = 0;
            while compno < (*l_tile).numcomps {
                let mut l_current_ptr = (*l_tile_comp).data;
                let l_nb_elem = ((*l_tile_comp).x1 - (*l_tile_comp).x0) as usize
                    * ((*l_tile_comp).y1 - (*l_tile_comp).y0) as usize;

                let mut i = 0;
                while i < l_nb_elem {
                    if (*l_tccp).qmfbid == 1 {
                        *l_current_ptr = (*l_current_ptr).wrapping_sub((*l_tccp).m_dc_level_shift);
                    } else {
                        *(l_current_ptr as *mut f32) =
                            (*l_current_ptr).wrapping_sub((*l_tccp).m_dc_level_shift) as f32;
                    }
                    l_current_ptr = l_current_ptr.add(1);
                    i += 1;
                }

                l_tccp = l_tccp.add(1);
                l_tile_comp = l_tile_comp.add(1);
                compno += 1;
            }
        }
    }

    /// Original C function: `opj_tcd_mct_encode` (openjpeg/src/lib/openjp2/tcd.c:2507).
    ///
    /// # Safety
    ///
    /// `p_tcd` must contain valid TCP/TCD tile pointers, and tile-component sample
    /// buffers must be valid for the tile geometry used to build MCT input slices.
    pub fn mct_encode(&mut self) -> Result<(), TcdError> {
        unsafe {
            let l_tile = (*self.tcd_image).tiles;
            let mut l_tile_comp = (*l_tile).comps.as_mut_ptr();
            let samples = ((*l_tile_comp).x1 - (*l_tile_comp).x0) as usize
                * ((*l_tile_comp).y1 - (*l_tile_comp).y0) as usize;
            let l_tcp = self.tcp;

            if (*self.tcp).mct == 0 {
                return Ok(());
            }

            if (*self.tcp).mct == 2 {
                if (*self.tcp).m_mct_coding_matrix.is_null() {
                    return Ok(());
                }

                let l_coding_matrix = core::slice::from_raw_parts(
                    (*self.tcp).m_mct_coding_matrix as *const f32,
                    ((*l_tile).numcomps as usize) * ((*l_tile).numcomps as usize),
                );
                let mut l_data = Vec::<&mut [i32]>::with_capacity((*l_tile).numcomps as usize);
                let mut i = 0;
                while i < (*l_tile).numcomps {
                    l_data.push(core::slice::from_raw_parts_mut(
                        (*l_tile_comp).data,
                        samples,
                    ));
                    l_tile_comp = l_tile_comp.add(1);
                    i += 1;
                }

                if mct::opj_mct_encode_custom(l_coding_matrix, &mut l_data, samples).is_err() {
                    return Err(TcdError::MctEncodeFailed);
                }
            } else if (*(*l_tcp).tccps).qmfbid == 0 {
                mct::opj_mct_encode_real(
                    core::slice::from_raw_parts_mut(
                        (*(*l_tile).comps.as_mut_ptr().add(0)).data as *mut f32,
                        samples,
                    ),
                    core::slice::from_raw_parts_mut(
                        (*(*l_tile).comps.as_mut_ptr().add(1)).data as *mut f32,
                        samples,
                    ),
                    core::slice::from_raw_parts_mut(
                        (*(*l_tile).comps.as_mut_ptr().add(2)).data as *mut f32,
                        samples,
                    ),
                );
            } else {
                mct::opj_mct_encode(
                    core::slice::from_raw_parts_mut(
                        (*(*l_tile).comps.as_mut_ptr().add(0)).data,
                        samples,
                    ),
                    core::slice::from_raw_parts_mut(
                        (*(*l_tile).comps.as_mut_ptr().add(1)).data,
                        samples,
                    ),
                    core::slice::from_raw_parts_mut(
                        (*(*l_tile).comps.as_mut_ptr().add(2)).data,
                        samples,
                    ),
                );
            }

            Ok(())
        }
    }

    /// Original C function: `opj_tcd_dwt_encode` (openjpeg/src/lib/openjp2/tcd.c:2565).
    ///
    /// # Safety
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
            let qmfbid = unsafe {
                let tcp = &*tcp_ptr;
                tcp.tccps_storage[compno].qmfbid
            };
            let tilec = &mut tile.comps[compno];
            let res = if qmfbid == 1 {
                dwt::opj_dwt_encode(tp, tilec)
            } else if qmfbid == 0 {
                dwt::opj_dwt_encode_real(tp, tilec)
            } else {
                Ok(())
            };
            if res.is_err() {
                return Err(TcdError::DwtEncodeFailed);
            }
        }

        Ok(())
    }

    /// Original C function: `opj_tcd_t1_encode` (openjpeg/src/lib/openjp2/tcd.c:2590).
    ///
    /// # Safety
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
                (
                    core::slice::from_raw_parts(tcp.mct_norms, (*image_ptr).numcomps as usize),
                    (*image_ptr).numcomps,
                )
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
        let ok = t1::opj_t1_encode_cblks(tp, tile, tcp, l_mct_norms, l_mct_numcomps);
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
    /// # Safety
    ///
    /// `p_tcd` must contain valid image/TCD tile pointers, each tile component
    /// destination buffer must be valid for its component sample count, and `p_src`
    /// must contain the complete packed tile payload for those components.
    pub fn copy_tile_data(&mut self, p_src: &[u8]) -> Result<(), TcdError> {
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
            let image_components = &image.comps_storage[..image.numcomps as usize];
            let mut src_offset = 0usize;

            for (l_img_comp, l_tilec) in image_components.iter().zip(tile.comps.iter_mut()) {
                let mut l_size_comp = l_img_comp.prec >> 3;
                let l_remaining = l_img_comp.prec & 7;
                let l_nb_elem =
                    (l_tilec.x1 - l_tilec.x0) as usize * (l_tilec.y1 - l_tilec.y0) as usize;

                if l_remaining != 0 {
                    l_size_comp += 1;
                }

                if l_size_comp == 3 {
                    l_size_comp = 4;
                }

                let dest = core::slice::from_raw_parts_mut(l_tilec.data, l_nb_elem);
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
                            src.chunks_exact(size_of::<i16>()).zip(dest.iter_mut())
                        {
                            *dest_sample = i16::from_ne_bytes([sample[0], sample[1]]) as i32;
                        }
                    } else {
                        for (sample, dest_sample) in
                            src.chunks_exact(size_of::<u16>()).zip(dest.iter_mut())
                        {
                            *dest_sample = u16::from_ne_bytes([sample[0], sample[1]]) as i32;
                        }
                    }
                    src_offset += l_nb_elem * size_of::<i16>();
                } else if l_size_comp == 4 {
                    let src = &p_src[src_offset..src_offset + l_nb_elem * size_of::<i32>()];
                    for (sample, dest_sample) in
                        src.chunks_exact(size_of::<i32>()).zip(dest.iter_mut())
                    {
                        *dest_sample =
                            i32::from_ne_bytes([sample[0], sample[1], sample[2], sample[3]]);
                    }
                    src_offset += l_nb_elem * size_of::<i32>();
                }
            }

            Ok(())
        }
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
