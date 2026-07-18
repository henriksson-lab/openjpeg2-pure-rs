use super::{dwt, event, j2k, mct, openjpeg, opj_intmath, t1, t2, tgt, thread};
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

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_pass {
    /// C type: `u32`
    pub rate: u32,
    /// C type: `f64`
    pub distortiondec: f64,
    /// C type: `u32`
    pub len: u32,
    /// C type: `OPJ_BITFIELD`
    pub term: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_layer {
    /// C type: `u32`
    pub numpasses: u32,
    /// C type: `u32`
    pub len: u32,
    /// C type: `f64`
    pub disto: f64,
    /// C type: `u8 *`
    pub data: *mut u8,
}

#[derive(Clone, Debug, Default)]
pub struct opj_tcd_cblk_enc {
    /// C type: `u8 *`
    pub data: *mut u8,
    pub data_storage: Vec<u8>,
    /// C type: `opj_tcd_layer_t *`
    pub layers: *mut opj_tcd_layer,
    pub layers_storage: Vec<opj_tcd_layer>,
    /// C type: `opj_tcd_pass_t *`
    pub passes: *mut opj_tcd_pass,
    pub passes_storage: Vec<opj_tcd_pass>,
    /// C type: `i32`
    pub x0: i32,
    /// C type: `i32`
    pub y0: i32,
    /// C type: `i32`
    pub x1: i32,
    /// C type: `i32`
    pub y1: i32,
    /// C type: `u32`
    pub numbps: u32,
    /// C type: `u32`
    pub numlenbits: u32,
    /// C type: `u32`
    pub data_size: u32,
    /// C type: `u32`
    pub numpasses: u32,
    /// C type: `u32`
    pub numpassesinlayers: u32,
    /// C type: `u32`
    pub totalpasses: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_seg_data_chunk {
    /// C type: `u8 *`
    pub data: *mut u8,
    /// C type: `u32`
    pub len: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_seg {
    /// C type: `u32`
    pub len: u32,
    /// C type: `u32`
    pub numpasses: u32,
    /// C type: `u32`
    pub real_num_passes: u32,
    /// C type: `u32`
    pub maxpasses: u32,
    /// C type: `u32`
    pub numnewpasses: u32,
    /// C type: `u32`
    pub newlen: u32,
}

#[derive(Clone, Debug, Default)]
pub struct opj_tcd_cblk_dec {
    /// C type: `opj_tcd_seg_t *`
    pub segs: *mut opj_tcd_seg,
    pub segs_storage: Vec<opj_tcd_seg>,
    /// C type: `opj_tcd_seg_data_chunk_t *`
    pub chunks: *mut opj_tcd_seg_data_chunk,
    pub chunks_storage: Vec<opj_tcd_seg_data_chunk>,
    /// C type: `i32`
    pub x0: i32,
    /// C type: `i32`
    pub y0: i32,
    /// C type: `i32`
    pub x1: i32,
    /// C type: `i32`
    pub y1: i32,
    /// C type: `u32`
    pub mb: u32,
    /// C type: `u32`
    pub numbps: u32,
    /// C type: `u32`
    pub numlenbits: u32,
    /// C type: `u32`
    pub numnewpasses: u32,
    /// C type: `u32`
    pub numsegs: u32,
    /// C type: `u32`
    pub real_num_segs: u32,
    /// C type: `u32`
    pub m_current_max_segs: u32,
    /// C type: `u32`
    pub numchunks: u32,
    /// C type: `u32`
    pub numchunksalloc: u32,
    /// C type: `i32 *`
    pub decoded_data: *mut i32,
    pub decoded_data_storage: Vec<i32>,
    /// C type: `OPJ_BOOL`
    pub corrupted: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub enum TcdCblks {
    #[default]
    None,
    Enc(*mut opj_tcd_cblk_enc),
    Dec(*mut opj_tcd_cblk_dec),
}

#[derive(Clone, Debug, Default)]
pub struct opj_tcd_precinct {
    /// C type: `i32`
    pub x0: i32,
    /// C type: `i32`
    pub y0: i32,
    /// C type: `i32`
    pub x1: i32,
    /// C type: `i32`
    pub y1: i32,
    /// C type: `u32`
    pub cw: u32,
    /// C type: `u32`
    pub ch: u32,
    /// C type: `union {                         /* code-blocks information */ opj_tcd_cblk_enc_t* enc; opj_tcd_cblk_dec_t* dec; void*               blocks; }`
    pub cblks: TcdCblks,
    pub cblks_enc_storage: Vec<opj_tcd_cblk_enc>,
    pub cblks_dec_storage: Vec<opj_tcd_cblk_dec>,
    /// C type: `u32`
    pub block_size: u32,
    /// C type: `opj_tgt_tree_t *`
    pub incltree: Option<Box<tgt::TgtTree>>,
    /// C type: `opj_tgt_tree_t *`
    pub imsbtree: Option<Box<tgt::TgtTree>>,
}

#[derive(Clone, Debug, Default)]
pub struct opj_tcd_band {
    /// C type: `i32`
    pub x0: i32,
    /// C type: `i32`
    pub y0: i32,
    /// C type: `i32`
    pub x1: i32,
    /// C type: `i32`
    pub y1: i32,
    /// C type: `u32`
    pub bandno: u32,
    /// C type: `opj_tcd_precinct_t *`
    pub precincts: *mut opj_tcd_precinct,
    pub precincts_storage: Vec<opj_tcd_precinct>,
    /// C type: `u32`
    pub precincts_data_size: u32,
    /// C type: `i32`
    pub numbps: i32,
    /// C type: `f32`
    pub stepsize: f32,
}

#[derive(Clone, Debug, Default)]
pub struct opj_tcd_resolution {
    /// C type: `i32`
    pub x0: i32,
    /// C type: `i32`
    pub y0: i32,
    /// C type: `i32`
    pub x1: i32,
    /// C type: `i32`
    pub y1: i32,
    /// C type: `u32`
    pub pw: u32,
    /// C type: `u32`
    pub ph: u32,
    /// C type: `u32`
    pub numbands: u32,
    /// C type: `opj_tcd_band_t[]`
    pub bands: [opj_tcd_band; 3],
    /// C type: `u32`
    pub win_x0: u32,
    /// C type: `u32`
    pub win_y0: u32,
    /// C type: `u32`
    pub win_x1: u32,
    /// C type: `u32`
    pub win_y1: u32,
}

#[derive(Clone, Debug, Default)]
pub struct opj_tcd_tilecomp {
    /// C type: `i32`
    pub x0: i32,
    /// C type: `i32`
    pub y0: i32,
    /// C type: `i32`
    pub x1: i32,
    /// C type: `i32`
    pub y1: i32,
    /// C type: `u32`
    pub compno: u32,
    /// C type: `u32`
    pub numresolutions: u32,
    /// C type: `u32`
    pub minimum_num_resolutions: u32,
    /// C type: `opj_tcd_resolution_t *`
    pub resolutions: *mut opj_tcd_resolution,
    pub resolutions_storage: Vec<opj_tcd_resolution>,
    /// C type: `u32`
    pub resolutions_size: u32,
    /// C type: `i32 *`
    pub data: *mut i32,
    pub data_storage: Vec<i32>,
    /// C type: `OPJ_BOOL`
    pub owns_data: bool,
    /// C type: `size_t`
    pub data_size_needed: usize,
    /// C type: `size_t`
    pub data_size: usize,
    /// C type: `i32 *`
    pub data_win: *mut i32,
    pub data_win_storage: Vec<i32>,
    /// C type: `u32`
    pub win_x0: u32,
    /// C type: `u32`
    pub win_y0: u32,
    /// C type: `u32`
    pub win_x1: u32,
    /// C type: `u32`
    pub win_y1: u32,
    /// C type: `usize`
    pub numpix: usize,
}

#[derive(Clone, Debug)]
pub struct opj_tcd_tile {
    /// C type: `i32`
    pub x0: i32,
    /// C type: `i32`
    pub y0: i32,
    /// C type: `i32`
    pub x1: i32,
    /// C type: `i32`
    pub y1: i32,
    /// C type: `u32`
    pub numcomps: u32,
    /// C type: `opj_tcd_tilecomp_t *`
    pub comps: Vec<opj_tcd_tilecomp>,
    /// C type: `usize`
    pub numpix: usize,
    /// C type: `f64`
    pub distotile: f64,
    /// C type: `f64[]`
    pub distolayer: [f64; 100],
    /// C type: `u32`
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

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_image {
    /// C type: `opj_tcd_tile_t *`
    pub tiles: *mut opj_tcd_tile,
}

#[derive(Debug, Default)]
pub struct opj_tcd {
    /// C type: `i32`
    pub tp_pos: i32,
    /// C type: `u32`
    pub tp_num: u32,
    /// C type: `u32`
    pub cur_tp_num: u32,
    /// C type: `u32`
    pub cur_totnum_tp: u32,
    /// C type: `u32`
    pub cur_pino: u32,
    /// C type: `opj_tcd_image_t *`
    pub tcd_image: *mut opj_tcd_image,
    /// C type: `opj_image_t *`
    pub image: *mut openjpeg::opj_image,
    /// C type: `opj_cp_t *`
    pub cp: *mut j2k::opj_cp,
    /// C type: `opj_tcp_t *`
    pub tcp: *mut j2k::opj_tcp,
    /// C type: `u32`
    pub tcd_tileno: u32,
    /// C type: `OPJ_BITFIELD`
    pub m_is_decoder: bool,
    /// C type: `opj_thread_pool_t *`
    pub thread_pool: Option<NonNull<thread::RustThreadPool>>,
    /// C type: `u32`
    pub win_x0: u32,
    /// C type: `u32`
    pub win_y0: u32,
    /// C type: `u32`
    pub win_x1: u32,
    /// C type: `u32`
    pub win_y1: u32,
    /// C type: `OPJ_BOOL`
    pub whole_tile_decoding: bool,
    /// C type: `OPJ_BOOL *`
    pub used_component: Vec<bool>,
}

#[derive(Debug, Default)]
pub struct opj_tcd_marker_info {
    /// C type: `OPJ_BOOL`
    pub need_plt: bool,
    /// C type: `u32`
    pub packet_count: u32,
    /// C type: `u32 *`
    pub p_packet_size: Vec<u32>,
}

/// Original C function: `tcd_dump` (openjpeg/src/lib/openjp2/tcd.c:51).
pub unsafe fn tcd_dump(tcd: *mut opj_tcd, img: *mut openjpeg::opj_image) {
    let _ = (tcd, img);
}

/// Original C function: `opj_tcd_create` (openjpeg/src/lib/openjp2/tcd.c:208).
pub unsafe fn opj_tcd_create(p_is_decoder: bool) -> *mut opj_tcd {
    Box::into_raw(Box::new(opj_tcd {
        m_is_decoder: p_is_decoder,
        tcd_image: Box::into_raw(Box::new(opj_tcd_image::default())),
        ..Default::default()
    }))
}

/// Original C function: `opj_tcd_rateallocate_fixed` (openjpeg/src/lib/openjp2/tcd.c:232).
pub unsafe fn opj_tcd_rateallocate_fixed(tcd: &mut opj_tcd) {
    let mut layno = 0;
    while layno < (*tcd.tcp).numlayers {
        opj_tcd_makelayer_fixed(tcd, layno, true);
        layno += 1;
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
pub unsafe fn opj_tcd_makelayer(tcd: &mut opj_tcd, layno: u32, thresh: f64, final_: bool) -> bool {
    let tcd_tile = (*tcd.tcd_image).tiles;
    let mut layer_allocation_is_same = true;

    (*tcd_tile).distolayer[layno as usize] = 0.0;

    let mut compno = 0;
    while compno < (*tcd_tile).numcomps {
        let tilec = (&mut (*tcd_tile).comps).as_mut_ptr().add(compno as usize);
        let mut resno = 0;
        while resno < (*tilec).numresolutions {
            let res = (*tilec).resolutions.add(resno as usize);
            let mut bandno = 0;
            while bandno < (*res).numbands {
                let band = (*res).bands.as_mut_ptr().add(bandno as usize);
                if opj_tcd_is_band_empty(&*band) {
                    bandno += 1;
                    continue;
                }

                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let prc = (*band).precincts.add(precno as usize);
                    let mut cblkno = 0;
                    while cblkno < (*prc).cw * (*prc).ch {
                        let cblk = match (*prc).cblks {
                            TcdCblks::Enc(cblks) => cblks.add(cblkno as usize),
                            _ => ptr::null_mut(),
                        };
                        let layer = (*cblk).layers.add(layno as usize);
                        let mut n;

                        if layno == 0 {
                            (*cblk).numpassesinlayers = 0;
                        }

                        n = (*cblk).numpassesinlayers;

                        if thresh < 0.0 {
                            n = (*cblk).totalpasses;
                        } else {
                            let mut passno = (*cblk).numpassesinlayers;
                            while passno < (*cblk).totalpasses {
                                let pass = (*cblk).passes.add(passno as usize);
                                let (dr, dd) = if n == 0 {
                                    ((*pass).rate, (*pass).distortiondec)
                                } else {
                                    let prev = (*cblk).passes.add((n - 1) as usize);
                                    (
                                        (*pass).rate - (*prev).rate,
                                        (*pass).distortiondec - (*prev).distortiondec,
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

                        if (*layer).numpasses != n - (*cblk).numpassesinlayers {
                            layer_allocation_is_same = false;
                            (*layer).numpasses = n - (*cblk).numpassesinlayers;
                        }

                        if (*layer).numpasses == 0 {
                            (*layer).disto = 0.0;
                            cblkno += 1;
                            continue;
                        }

                        if (*cblk).numpassesinlayers == 0 {
                            let pass = (*cblk).passes.add((n - 1) as usize);
                            (*layer).len = (*pass).rate;
                            (*layer).data = (*cblk).data;
                            (*layer).disto = (*pass).distortiondec;
                        } else {
                            let pass = (*cblk).passes.add((n - 1) as usize);
                            let prev = (*cblk).passes.add(((*cblk).numpassesinlayers - 1) as usize);
                            (*layer).len = (*pass).rate - (*prev).rate;
                            (*layer).data = (*cblk).data.add((*prev).rate as usize);
                            (*layer).disto = (*pass).distortiondec - (*prev).distortiondec;
                        }

                        (*tcd_tile).distolayer[layno as usize] += (*layer).disto;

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
    layer_allocation_is_same
}

/// Original C function: `opj_tcd_makelayer_fixed` (openjpeg/src/lib/openjp2/tcd.c:355).
pub unsafe fn opj_tcd_makelayer_fixed(tcd: &mut opj_tcd, layno: u32, final_: bool) {
    let tcd_tile = (*tcd.tcd_image).tiles;
    let tcd_tcp = tcd.tcp;
    let cp = tcd.cp;
    let matrice_ptr = (*cp).m_specific_param.m_enc.m_matrice as *const i32;

    let mut compno = 0;
    while compno < (*tcd_tile).numcomps {
        let tilec = (&mut (*tcd_tile).comps).as_mut_ptr().add(compno as usize);
        let img_comp = ((*tcd.image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
        let mut matrice = [[[0i32; 3]; 33]; 100];

        let mut i = 0;
        while i < (*tcd_tcp).numlayers {
            let mut j = 0;
            while j < (*tilec).numresolutions {
                let mut k = 0;
                while k < 3 {
                    let idx = (i * (*tilec).numresolutions * 3 + j * 3 + k) as usize;
                    matrice[i as usize][j as usize][k as usize] =
                        ((*matrice_ptr.add(idx) as f32) * ((*img_comp).prec as f32 / 16.0)) as i32;
                    k += 1;
                }
                j += 1;
            }
            i += 1;
        }

        let mut resno = 0;
        while resno < (*tilec).numresolutions {
            let res = (*tilec).resolutions.add(resno as usize);
            let mut bandno = 0;
            while bandno < (*res).numbands {
                let band = (*res).bands.as_mut_ptr().add(bandno as usize);
                if opj_tcd_is_band_empty(&*band) {
                    bandno += 1;
                    continue;
                }
                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let prc = (*band).precincts.add(precno as usize);
                    let mut cblkno = 0;
                    while cblkno < (*prc).cw * (*prc).ch {
                        let cblk = match (*prc).cblks {
                            TcdCblks::Enc(cblks) => cblks.add(cblkno as usize),
                            _ => ptr::null_mut(),
                        };
                        let layer = (*cblk).layers.add(layno as usize);
                        let imsb = (*img_comp).prec as i32 - (*cblk).numbps as i32;
                        let value;

                        if layno == 0 {
                            let mut v = matrice[layno as usize][resno as usize][bandno as usize];
                            if imsb >= v {
                                v = 0;
                            } else {
                                v -= imsb;
                            }
                            value = v;
                        } else {
                            let prev =
                                matrice[(layno - 1) as usize][resno as usize][bandno as usize];
                            let mut v =
                                matrice[layno as usize][resno as usize][bandno as usize] - prev;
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
                            (*layer).len = (*(*cblk).passes.add((n - 1) as usize)).rate;
                            (*layer).data = (*cblk).data;
                        } else {
                            let pass = (*cblk).passes.add((n - 1) as usize);
                            let prev = (*cblk).passes.add(((*cblk).numpassesinlayers - 1) as usize);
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

/// Original C function: `opj_tcd_rateallocate` (openjpeg/src/lib/openjp2/tcd.c:465).
pub unsafe fn opj_tcd_rateallocate(
    tcd: &mut opj_tcd,
    dest: *mut u8,
    len: u32,
    mut cstr_info: Option<&mut openjpeg::opj_codestream_info>,
    mut p_manager: Option<&mut event::EventManager>,
) {
    let cp = tcd.cp;
    let tcd_tile = (*tcd.tcd_image).tiles;
    let tcd_tcp = tcd.tcp;
    let l_enc = &raw const (*cp).m_specific_param.m_enc;
    let rates = (*tcd_tcp).rates.as_ptr();
    let distoratio = (*tcd_tcp).distoratio.as_ptr();
    let mut min = f64::MAX;
    let mut max = 0.0f64;
    let mut cumdisto = [0.0f64; 100];
    let k = 1.0f64;
    let mut max_se = 0.0f64;

    (*tcd_tile).numpix = 0;

    let mut compno = 0;
    while compno < (*tcd_tile).numcomps {
        let tilec = (&mut (*tcd_tile).comps).as_mut_ptr().add(compno as usize);
        let img_comp = ((*tcd.image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
        (*tilec).numpix = 0;

        let mut resno = 0;
        while resno < (*tilec).numresolutions {
            let res = (*tilec).resolutions.add(resno as usize);
            let mut bandno = 0;
            while bandno < (*res).numbands {
                let band = (*res).bands.as_mut_ptr().add(bandno as usize);
                if opj_tcd_is_band_empty(&*band) {
                    bandno += 1;
                    continue;
                }

                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let prc = (*band).precincts.add(precno as usize);
                    let mut cblkno = 0;
                    while cblkno < (*prc).cw * (*prc).ch {
                        let cblk = match (*prc).cblks {
                            TcdCblks::Enc(cblks) => cblks.add(cblkno as usize),
                            _ => ptr::null_mut(),
                        };
                        let mut passno = 0;
                        while passno < (*cblk).totalpasses {
                            let pass = (*cblk).passes.add(passno as usize);
                            let (dr, dd) = if passno == 0 {
                                ((*pass).rate as i32, (*pass).distortiondec)
                            } else {
                                let prev = (*cblk).passes.add((passno - 1) as usize);
                                (
                                    ((*pass).rate - (*prev).rate) as i32,
                                    (*pass).distortiondec - (*prev).distortiondec,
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
                            passno += 1;
                        }

                        let cblk_pix_count =
                            ((*cblk).x1 - (*cblk).x0) as usize * ((*cblk).y1 - (*cblk).y0) as usize;
                        (*tcd_tile).numpix += cblk_pix_count;
                        (*tilec).numpix += cblk_pix_count;
                        cblkno += 1;
                    }
                    precno += 1;
                }
                bandno += 1;
            }
            resno += 1;
        }

        let max_sample = (1u64 << (*img_comp).prec) as f64 - 1.0;
        max_se += (max_sample * max_sample) * (*tilec).numpix as f64;
        compno += 1;
    }

    let cstr_info_raw = cstr_info
        .as_deref_mut()
        .map_or(ptr::null_mut(), |cstr_info| cstr_info as *mut _);

    if let Some(cstr_info) = cstr_info.as_deref_mut() {
        let tile_info = cstr_info.tile.add(tcd.tcd_tileno as usize);
        (*tile_info).numpix = (*tcd_tile).numpix as i32;
        (*tile_info).distotile = (*tcd_tile).distotile;
        (*tile_info)
            .thresh_storage
            .resize((*tcd_tcp).numlayers as usize, 0.0);
        (*tile_info).thresh = (*tile_info).thresh_storage.as_mut_ptr();
    }

    let mut layno = 0;
    while layno < (*tcd_tcp).numlayers {
        let mut lo = min;
        let mut hi = max;
        let maxlen = if *rates.add(layno as usize) > 0.0 {
            opj_intmath::opj_uint_min((*rates.add(layno as usize)).ceil() as u32, len)
        } else {
            len
        };
        let goodthresh;
        let mut stable_thresh = 0.0f64;
        let distotarget = (*tcd_tile).distotile
            - ((k * max_se) / 10.0f64.powf(*distoratio.add(layno as usize) as f64 / 10.0));

        if (((*l_enc).m_quality_layer_alloc_strategy
            == j2k::QualityLayerAllocationStrategy::RateDistortionRatio)
            && (*rates.add(layno as usize) > 0.0))
            || (((*l_enc).m_quality_layer_alloc_strategy
                == j2k::QualityLayerAllocationStrategy::FixedDistortionRatio)
                && (*distoratio.add(layno as usize) > 0.0))
        {
            let mut t2 = t2::opj_t2_create(tcd.image, cp);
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

                let layer_allocation_is_same =
                    opj_tcd_makelayer(tcd, layno, thresh, false) && i != 0;
                if (*l_enc).m_quality_layer_alloc_strategy
                    == j2k::QualityLayerAllocationStrategy::FixedDistortionRatio
                {
                    if (u32::from((*cp).rsiz) >= u32::from(OPJ_PROFILE_CINEMA_2K)
                        && u32::from((*cp).rsiz) <= u32::from(OPJ_PROFILE_CINEMA_S4K))
                        || (u32::from((*cp).rsiz) >= u32::from(OPJ_PROFILE_IMF_2K)
                            && u32::from((*cp).rsiz) <= (u32::from(OPJ_PROFILE_IMF_8K_R) | 0x009b))
                    {
                        if t2::opj_t2_encode_packets(
                            &mut t2,
                            tcd.tcd_tileno,
                            tcd_tile,
                            layno + 1,
                            dest,
                            maxlen,
                            cstr_info_raw,
                            ptr::null_mut(),
                            tcd.cur_tp_num,
                            tcd.tp_pos,
                            tcd.cur_pino,
                            t2::T2Mode::ThresholdCalculation,
                            p_manager.as_deref_mut(),
                        )
                        .is_err()
                        {
                            lo = thresh;
                            i += 1;
                            continue;
                        } else {
                            distoachieved = if layno == 0 {
                                (*tcd_tile).distolayer[0]
                            } else {
                                cumdisto[(layno - 1) as usize]
                                    + (*tcd_tile).distolayer[layno as usize]
                            };

                            if distoachieved < distotarget {
                                hi = thresh;
                                stable_thresh = thresh;
                                i += 1;
                                continue;
                            } else {
                                lo = thresh;
                            }
                        }
                    } else {
                        distoachieved = if layno == 0 {
                            (*tcd_tile).distolayer[0]
                        } else {
                            cumdisto[(layno - 1) as usize] + (*tcd_tile).distolayer[layno as usize]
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
                    || (!layer_allocation_is_same
                        && t2::opj_t2_encode_packets(
                            &mut t2,
                            tcd.tcd_tileno,
                            tcd_tile,
                            layno + 1,
                            dest,
                            maxlen,
                            cstr_info_raw,
                            ptr::null_mut(),
                            tcd.cur_tp_num,
                            tcd.tp_pos,
                            tcd.cur_pino,
                            t2::T2Mode::ThresholdCalculation,
                            p_manager.as_deref_mut(),
                        )
                        .is_err())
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
            let tile_info = cstr_info.tile.add(tcd.tcd_tileno as usize);
            *(*tile_info).thresh.add(layno as usize) = goodthresh;
        }

        opj_tcd_makelayer(tcd, layno, goodthresh, true);
        cumdisto[layno as usize] = if layno == 0 {
            (*tcd_tile).distolayer[0]
        } else {
            cumdisto[(layno - 1) as usize] + (*tcd_tile).distolayer[layno as usize]
        };
        layno += 1;
    }
}

/// Original C function: `opj_tcd_init` (openjpeg/src/lib/openjp2/tcd.c:714).
pub unsafe fn opj_tcd_init(
    p_tcd: &mut opj_tcd,
    p_image: &mut openjpeg::opj_image,
    p_cp: &mut j2k::opj_cp,
    p_tp: Option<&mut thread::RustThreadPool>,
) {
    p_tcd.image = p_image as *mut openjpeg::opj_image;
    p_tcd.cp = p_cp as *mut j2k::opj_cp;

    (*p_tcd.tcd_image).tiles = Box::into_raw(Box::new(opj_tcd_tile::default()));

    (*(*p_tcd.tcd_image).tiles).comps =
        vec![opj_tcd_tilecomp::default(); p_image.numcomps as usize];
    (*(*p_tcd.tcd_image).tiles).numcomps = p_image.numcomps;
    p_tcd.tp_pos = 0;
    p_tcd.thread_pool = p_tp.map(NonNull::from);
}

/// Original C function: `opj_tcd_destroy` (openjpeg/src/lib/openjp2/tcd.c:744).
pub unsafe fn opj_tcd_destroy(tcd: *mut opj_tcd) {
    if !tcd.is_null() {
        opj_tcd_free_tile(tcd);

        if !(*tcd).tcd_image.is_null() {
            drop(Box::from_raw((*tcd).tcd_image));
            (*tcd).tcd_image = ptr::null_mut();
        }

        drop(Box::from_raw(tcd));
    }
}

/// Original C function: `opj_alloc_tile_component_data` (openjpeg/src/lib/openjp2/tcd.c:760).
pub fn opj_alloc_tile_component_data(l_tilec: &mut opj_tcd_tilecomp) {
    if l_tilec.data.is_null()
        || ((l_tilec.data_size_needed > l_tilec.data_size) && !l_tilec.owns_data)
    {
        let sample_count = l_tilec.data_size_needed / size_of::<i32>();
        l_tilec.data_storage = vec![0; sample_count];
        l_tilec.data = if l_tilec.data_storage.is_empty() {
            ptr::null_mut()
        } else {
            l_tilec.data_storage.as_mut_ptr()
        };
        l_tilec.data_size = l_tilec.data_size_needed;
        l_tilec.owns_data = true;
    } else if l_tilec.data_size_needed > l_tilec.data_size {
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

/// Original C function: `opj_tcd_init_tile` (openjpeg/src/lib/openjp2/tcd.c:791).
pub unsafe fn opj_tcd_init_tile(
    p_tcd: *mut opj_tcd,
    p_tile_no: u32,
    is_encoder: bool,
    sizeof_block: usize,
    manager: Option<&mut event::EventManager>,
) -> bool {
    let manager = manager.map_or(ptr::null_mut(), |manager| {
        manager as *mut event::EventManager
    });
    let l_cp = (*p_tcd).cp;
    let l_tcp = ((*l_cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tccp = (*l_tcp).tccps as *mut j2k::opj_tccp;
    let mut l_tilec = (&mut (*l_tile).comps).as_mut_ptr();
    let l_image = (*p_tcd).image;
    let mut l_image_comp = (*l_image).comps as *mut openjpeg::opj_image_comp;
    let p = p_tile_no % (*l_cp).tw;
    let q = p_tile_no / (*l_cp).tw;

    let l_tx0 = (*l_cp).tx0 + p * (*l_cp).tdx;
    (*l_tile).x0 = opj_intmath::opj_uint_max(l_tx0, (*l_image).x0) as i32;
    (*l_tile).x1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_tx0, (*l_cp).tdx),
        (*l_image).x1,
    ) as i32;
    if (*l_tile).x0 < 0 || (*l_tile).x1 <= (*l_tile).x0 {
        event::opj_event_msg(
            manager,
            event::EventKind::Error,
            c"Tile X coordinates are not supported\n",
        );
        return false;
    }

    let l_ty0 = (*l_cp).ty0 + q * (*l_cp).tdy;
    (*l_tile).y0 = opj_intmath::opj_uint_max(l_ty0, (*l_image).y0) as i32;
    (*l_tile).y1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_ty0, (*l_cp).tdy),
        (*l_image).y1,
    ) as i32;
    if (*l_tile).y0 < 0 || (*l_tile).y1 <= (*l_tile).y0 {
        event::opj_event_msg(
            manager,
            event::EventKind::Error,
            c"Tile Y coordinates are not supported\n",
        );
        return false;
    }

    if (*l_tccp).numresolutions == 0 {
        event::opj_event_msg(
            manager,
            event::EventKind::Error,
            c"tiles require at least one resolution\n",
        );
        return false;
    }

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        (*l_image_comp).resno_decoded = 0;
        (*l_tilec).x0 = opj_intmath::opj_int_ceildiv((*l_tile).x0, (*l_image_comp).dx as i32);
        (*l_tilec).y0 = opj_intmath::opj_int_ceildiv((*l_tile).y0, (*l_image_comp).dy as i32);
        (*l_tilec).x1 = opj_intmath::opj_int_ceildiv((*l_tile).x1, (*l_image_comp).dx as i32);
        (*l_tilec).y1 = opj_intmath::opj_int_ceildiv((*l_tile).y1, (*l_image_comp).dy as i32);
        (*l_tilec).compno = compno;
        (*l_tilec).numresolutions = (*l_tccp).numresolutions;

        let l_dec = &raw const (*l_cp).m_specific_param.m_dec;
        if (*l_tccp).numresolutions < (*l_dec).m_reduce {
            (*l_tilec).minimum_num_resolutions = 1;
        } else {
            (*l_tilec).minimum_num_resolutions = (*l_tccp).numresolutions - (*l_dec).m_reduce;
        }

        if is_encoder {
            let w = ((*l_tilec).x1 - (*l_tilec).x0) as usize;
            let h = ((*l_tilec).y1 - (*l_tilec).y0) as usize;
            if h > 0 && w > usize::MAX / h {
                event::opj_event_msg(
                    manager,
                    event::EventKind::Error,
                    c"Size of tile data exceeds system limits\n",
                );
                return false;
            }
            let mut l_tile_data_size = w * h;
            if usize::MAX / size_of::<u32>() < l_tile_data_size {
                event::opj_event_msg(
                    manager,
                    event::EventKind::Error,
                    c"Size of tile data exceeds system limits\n",
                );
                return false;
            }
            l_tile_data_size *= size_of::<u32>();
            (*l_tilec).data_size_needed = l_tile_data_size;
        }

        let l_data_size = (*l_tilec).numresolutions * size_of::<opj_tcd_resolution>() as u32;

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
        (*l_tilec).resolutions = (*l_tilec).resolutions_storage.as_mut_ptr();
        (*l_tilec).resolutions_size = ((*l_tilec).resolutions_storage.len())
            .wrapping_mul(size_of::<opj_tcd_resolution>())
            as u32;

        let mut l_level_no = (*l_tilec).numresolutions;
        let mut l_res = (*l_tilec).resolutions;
        let mut l_step_size = (*l_tccp).stepsizes;

        let mut resno = 0;
        while resno < (*l_tilec).numresolutions {
            let mut l_x0b;
            let mut l_y0b;
            l_level_no -= 1;
            (*l_res).x0 = opj_intmath::opj_int_ceildivpow2((*l_tilec).x0, l_level_no as i32);
            (*l_res).y0 = opj_intmath::opj_int_ceildivpow2((*l_tilec).y0, l_level_no as i32);
            (*l_res).x1 = opj_intmath::opj_int_ceildivpow2((*l_tilec).x1, l_level_no as i32);
            (*l_res).y1 = opj_intmath::opj_int_ceildivpow2((*l_tilec).y1, l_level_no as i32);

            let l_pdx = *((*l_tccp).prcw).add(resno as usize);
            let l_pdy = *((*l_tccp).prch).add(resno as usize);
            let l_tl_prc_x_start =
                opj_intmath::opj_int_floordivpow2((*l_res).x0, l_pdx as i32) << l_pdx;
            let l_tl_prc_y_start =
                opj_intmath::opj_int_floordivpow2((*l_res).y0, l_pdy as i32) << l_pdy;
            let tmp_x =
                (opj_intmath::opj_int_ceildivpow2((*l_res).x1, l_pdx as i32) as u32) << l_pdx;
            if tmp_x > i32::MAX as u32 {
                event::opj_event_msg(manager, event::EventKind::Error, c"Integer overflow\n");
                return false;
            }
            let l_br_prc_x_end = tmp_x as i32;
            let tmp_y =
                (opj_intmath::opj_int_ceildivpow2((*l_res).y1, l_pdy as i32) as u32) << l_pdy;
            if tmp_y > i32::MAX as u32 {
                event::opj_event_msg(manager, event::EventKind::Error, c"Integer overflow\n");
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
                event::opj_event_msg(
                    manager,
                    event::EventKind::Error,
                    c"Size of tile data exceeds system limits\n",
                );
                return false;
            }
            let l_nb_precincts = (*l_res).pw * (*l_res).ph;
            if u32::MAX / (size_of::<opj_tcd_precinct>() as u32) < l_nb_precincts {
                event::opj_event_msg(
                    manager,
                    event::EventKind::Error,
                    c"Size of tile data exceeds system limits\n",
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
                    opj_intmath::opj_int_ceildivpow2(l_tl_prc_x_start, 1),
                    opj_intmath::opj_int_ceildivpow2(l_tl_prc_y_start, 1),
                    l_pdx - 1,
                    l_pdy - 1,
                )
            };

            let cblkwidthexpn = opj_intmath::opj_uint_min((*l_tccp).cblkw, cbgwidthexpn);
            let cblkheightexpn = opj_intmath::opj_uint_min((*l_tccp).cblkh, cbgheightexpn);
            let mut l_band = (*l_res).bands.as_mut_ptr();

            let mut bandno = 0;
            while bandno < (*l_res).numbands {
                if resno == 0 {
                    (*l_band).bandno = 0;
                    (*l_band).x0 =
                        opj_intmath::opj_int_ceildivpow2((*l_tilec).x0, l_level_no as i32);
                    (*l_band).y0 =
                        opj_intmath::opj_int_ceildivpow2((*l_tilec).y0, l_level_no as i32);
                    (*l_band).x1 =
                        opj_intmath::opj_int_ceildivpow2((*l_tilec).x1, l_level_no as i32);
                    (*l_band).y1 =
                        opj_intmath::opj_int_ceildivpow2((*l_tilec).y1, l_level_no as i32);
                } else {
                    (*l_band).bandno = bandno + 1;
                    l_x0b = ((*l_band).bandno & 1) as i32;
                    l_y0b = ((*l_band).bandno >> 1) as i32;
                    (*l_band).x0 = opj_intmath::opj_int64_ceildivpow2(
                        (*l_tilec).x0 as i64 - ((l_x0b as i64) << l_level_no),
                        (l_level_no + 1) as i32,
                    );
                    (*l_band).y0 = opj_intmath::opj_int64_ceildivpow2(
                        (*l_tilec).y0 as i64 - ((l_y0b as i64) << l_level_no),
                        (l_level_no + 1) as i32,
                    );
                    (*l_band).x1 = opj_intmath::opj_int64_ceildivpow2(
                        (*l_tilec).x1 as i64 - ((l_x0b as i64) << l_level_no),
                        (l_level_no + 1) as i32,
                    );
                    (*l_band).y1 = opj_intmath::opj_int64_ceildivpow2(
                        (*l_tilec).y1 as i64 - ((l_y0b as i64) << l_level_no),
                        (l_level_no + 1) as i32,
                    );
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
                (*l_band).precincts = if (*l_band).precincts_storage.is_empty() {
                    ptr::null_mut()
                } else {
                    (*l_band).precincts_storage.as_mut_ptr()
                };

                let mut l_current_precinct = (*l_band).precincts;
                let mut precno = 0;
                while precno < l_nb_precincts {
                    let cbgxstart =
                        tlcbgxstart + (precno % (*l_res).pw) as i32 * (1 << cbgwidthexpn);
                    let cbgystart =
                        tlcbgystart + (precno / (*l_res).pw) as i32 * (1 << cbgheightexpn);
                    let cbgxend = cbgxstart + (1 << cbgwidthexpn);
                    let cbgyend = cbgystart + (1 << cbgheightexpn);

                    (*l_current_precinct).x0 = opj_intmath::opj_int_max(cbgxstart, (*l_band).x0);
                    (*l_current_precinct).y0 = opj_intmath::opj_int_max(cbgystart, (*l_band).y0);
                    (*l_current_precinct).x1 = opj_intmath::opj_int_min(cbgxend, (*l_band).x1);
                    (*l_current_precinct).y1 = opj_intmath::opj_int_min(cbgyend, (*l_band).y1);

                    let tlcblkxstart = opj_intmath::opj_int_floordivpow2(
                        (*l_current_precinct).x0,
                        cblkwidthexpn as i32,
                    ) << cblkwidthexpn;
                    let tlcblkystart = opj_intmath::opj_int_floordivpow2(
                        (*l_current_precinct).y0,
                        cblkheightexpn as i32,
                    ) << cblkheightexpn;
                    let brcblkxend = opj_intmath::opj_int_ceildivpow2(
                        (*l_current_precinct).x1,
                        cblkwidthexpn as i32,
                    ) << cblkwidthexpn;
                    let brcblkyend = opj_intmath::opj_int_ceildivpow2(
                        (*l_current_precinct).y1,
                        cblkheightexpn as i32,
                    ) << cblkheightexpn;

                    (*l_current_precinct).cw =
                        ((brcblkxend - tlcblkxstart) >> cblkwidthexpn) as u32;
                    (*l_current_precinct).ch =
                        ((brcblkyend - tlcblkystart) >> cblkheightexpn) as u32;
                    let l_nb_code_blocks = (*l_current_precinct).cw * (*l_current_precinct).ch;
                    if u32::MAX / (sizeof_block as u32) < l_nb_code_blocks {
                        event::opj_event_msg(
                            manager,
                            event::EventKind::Error,
                            c"Size of code block data exceeds system limits\n",
                        );
                        return false;
                    }
                    if is_encoder {
                        if (*l_current_precinct).cblks_enc_storage.len() < l_nb_code_blocks as usize
                        {
                            (*l_current_precinct)
                                .cblks_enc_storage
                                .resize(l_nb_code_blocks as usize, opj_tcd_cblk_enc::default());
                            (*l_current_precinct).block_size =
                                ((*l_current_precinct).cblks_enc_storage.len())
                                    .wrapping_mul(size_of::<opj_tcd_cblk_enc>())
                                    as u32;
                        }
                        (*l_current_precinct).cblks =
                            if (*l_current_precinct).cblks_enc_storage.is_empty() {
                                TcdCblks::None
                            } else {
                                TcdCblks::Enc((*l_current_precinct).cblks_enc_storage.as_mut_ptr())
                            };
                    } else {
                        if (*l_current_precinct).cblks_dec_storage.len() < l_nb_code_blocks as usize
                        {
                            (*l_current_precinct)
                                .cblks_dec_storage
                                .resize(l_nb_code_blocks as usize, opj_tcd_cblk_dec::default());
                            (*l_current_precinct).block_size =
                                ((*l_current_precinct).cblks_dec_storage.len())
                                    .wrapping_mul(size_of::<opj_tcd_cblk_dec>())
                                    as u32;
                        }
                        (*l_current_precinct).cblks =
                            if (*l_current_precinct).cblks_dec_storage.is_empty() {
                                TcdCblks::None
                            } else {
                                TcdCblks::Dec((*l_current_precinct).cblks_dec_storage.as_mut_ptr())
                            };
                    }

                    if (*l_current_precinct).incltree.is_none() {
                        (*l_current_precinct).incltree =
                            tgt::opj_tgt_create((*l_current_precinct).cw, (*l_current_precinct).ch)
                                .ok();
                    } else if tgt::opj_tgt_init(
                        (*l_current_precinct).incltree.as_mut().unwrap(),
                        (*l_current_precinct).cw,
                        (*l_current_precinct).ch,
                    )
                    .is_err()
                    {
                        (*l_current_precinct).incltree = None;
                    }

                    if (*l_current_precinct).imsbtree.is_none() {
                        (*l_current_precinct).imsbtree =
                            tgt::opj_tgt_create((*l_current_precinct).cw, (*l_current_precinct).ch)
                                .ok();
                    } else if tgt::opj_tgt_init(
                        (*l_current_precinct).imsbtree.as_mut().unwrap(),
                        (*l_current_precinct).cw,
                        (*l_current_precinct).ch,
                    )
                    .is_err()
                    {
                        (*l_current_precinct).imsbtree = None;
                    }
                    if (*l_current_precinct).incltree.is_none()
                        || (*l_current_precinct).imsbtree.is_none()
                    {
                        event::opj_event_msg(
                            manager,
                            event::EventKind::Error,
                            c"Failed to allocate tag-tree data\n",
                        );
                        return false;
                    }

                    let mut cblkno = 0;
                    while cblkno < l_nb_code_blocks {
                        let cblkxstart = tlcblkxstart
                            + (cblkno % (*l_current_precinct).cw) as i32 * (1 << cblkwidthexpn);
                        let cblkystart = tlcblkystart
                            + (cblkno / (*l_current_precinct).cw) as i32 * (1 << cblkheightexpn);
                        let cblkxend = cblkxstart + (1 << cblkwidthexpn);
                        let cblkyend = cblkystart + (1 << cblkheightexpn);

                        if is_encoder {
                            let l_code_block = match (*l_current_precinct).cblks {
                                TcdCblks::Enc(cblks) => cblks.add(cblkno as usize),
                                _ => ptr::null_mut(),
                            };
                            opj_tcd_code_block_enc_allocate(&mut *l_code_block);
                            (*l_code_block).x0 =
                                opj_intmath::opj_int_max(cblkxstart, (*l_current_precinct).x0);
                            (*l_code_block).y0 =
                                opj_intmath::opj_int_max(cblkystart, (*l_current_precinct).y0);
                            (*l_code_block).x1 =
                                opj_intmath::opj_int_min(cblkxend, (*l_current_precinct).x1);
                            (*l_code_block).y1 =
                                opj_intmath::opj_int_min(cblkyend, (*l_current_precinct).y1);
                            opj_tcd_code_block_enc_allocate_data(&mut *l_code_block);
                        } else {
                            let l_code_block = match (*l_current_precinct).cblks {
                                TcdCblks::Dec(cblks) => cblks.add(cblkno as usize),
                                _ => ptr::null_mut(),
                            };
                            opj_tcd_code_block_dec_allocate(&mut *l_code_block);
                            (*l_code_block).x0 =
                                opj_intmath::opj_int_max(cblkxstart, (*l_current_precinct).x0);
                            (*l_code_block).y0 =
                                opj_intmath::opj_int_max(cblkystart, (*l_current_precinct).y0);
                            (*l_code_block).x1 =
                                opj_intmath::opj_int_min(cblkxend, (*l_current_precinct).x1);
                            (*l_code_block).y1 =
                                opj_intmath::opj_int_min(cblkyend, (*l_current_precinct).y1);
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

/// Original C function: `opj_tcd_init_encode_tile` (openjpeg/src/lib/openjp2/tcd.c:1266).
pub unsafe fn opj_tcd_init_encode_tile(
    p_tcd: *mut opj_tcd,
    p_tile_no: u32,
    p_manager: Option<&mut event::EventManager>,
) -> bool {
    opj_tcd_init_tile(
        p_tcd,
        p_tile_no,
        true,
        size_of::<opj_tcd_cblk_enc>(),
        p_manager,
    )
}

/// Original C function: `opj_tcd_init_decode_tile` (openjpeg/src/lib/openjp2/tcd.c:1273).
pub unsafe fn opj_tcd_init_decode_tile(
    p_tcd: *mut opj_tcd,
    p_tile_no: u32,
    p_manager: Option<&mut event::EventManager>,
) -> bool {
    opj_tcd_init_tile(
        p_tcd,
        p_tile_no,
        false,
        size_of::<opj_tcd_cblk_dec>(),
        p_manager,
    )
}

/// Original C function: `opj_tcd_code_block_enc_allocate` (openjpeg/src/lib/openjp2/tcd.c:1283).
pub fn opj_tcd_code_block_enc_allocate(p_code_block: &mut opj_tcd_cblk_enc) {
    if p_code_block.layers.is_null() {
        p_code_block.layers_storage = vec![opj_tcd_layer::default(); 100];
        p_code_block.layers = p_code_block.layers_storage.as_mut_ptr();
    }
    if p_code_block.passes.is_null() {
        p_code_block.passes_storage = vec![opj_tcd_pass::default(); 100];
        p_code_block.passes = p_code_block.passes_storage.as_mut_ptr();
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
    if p_code_block.segs.is_null() {
        p_code_block.segs_storage = vec![opj_tcd_seg::default(); OPJ_J2K_DEFAULT_NB_SEGS as usize];
        p_code_block.segs = p_code_block.segs_storage.as_mut_ptr();
        p_code_block.m_current_max_segs = OPJ_J2K_DEFAULT_NB_SEGS;
    } else {
        let l_segs_storage = core::mem::take(&mut p_code_block.segs_storage);
        let l_current_max_segs = p_code_block.m_current_max_segs;
        let l_chunks_storage = core::mem::take(&mut p_code_block.chunks_storage);
        let l_numchunksalloc = p_code_block.numchunksalloc;

        *p_code_block = opj_tcd_cblk_dec::default();
        p_code_block.segs_storage = l_segs_storage;
        p_code_block.segs = p_code_block.segs_storage.as_mut_ptr();
        p_code_block.m_current_max_segs = l_current_max_segs;
        for seg in p_code_block
            .segs_storage
            .iter_mut()
            .take(l_current_max_segs as usize)
        {
            opj_tcd_reinit_segment(seg);
        }
        p_code_block.chunks_storage = l_chunks_storage;
        p_code_block.chunks = if p_code_block.chunks_storage.is_empty() {
            ptr::null_mut()
        } else {
            p_code_block.chunks_storage.as_mut_ptr()
        };
        p_code_block.numchunksalloc = l_numchunksalloc;
    }
}

/// Original C function: `opj_tcd_get_decoded_tile_size` (openjpeg/src/lib/openjp2/tcd.c:1394).
///
/// # Safety
///
/// `p_tcd.image`, `p_tcd.tcd_image`, `(*p_tcd.tcd_image).tiles`, the image
/// component buffer, and each referenced tile-component resolution buffer must
/// be valid for the component/resolution counts stored in the codec state.
pub unsafe fn opj_tcd_get_decoded_tile_size(
    p_tcd: &opj_tcd,
    take_into_account_partial_decoding: bool,
) -> Result<u32, TcdError> {
    let mut l_data_size = 0u32;
    let image = &*p_tcd.image;
    let tile = &*(*p_tcd.tcd_image).tiles;
    let image_components = core::slice::from_raw_parts(
        image.comps as *const openjpeg::opj_image_comp,
        image.numcomps as usize,
    );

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
            .resolutions
            .add((l_tile_comp.minimum_num_resolutions - 1) as usize);
        let (w, h) = if take_into_account_partial_decoding && !p_tcd.whole_tile_decoding {
            (
                (*l_res).win_x1 - (*l_res).win_x0,
                (*l_res).win_y1 - (*l_res).win_y0,
            )
        } else {
            (
                ((*l_res).x1 - (*l_res).x0) as u32,
                ((*l_res).y1 - (*l_res).y0) as u32,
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
pub unsafe fn opj_tcd_encode_tile(
    p_tcd: *mut opj_tcd,
    p_tile_no: u32,
    p_dest: *mut u8,
    p_max_length: u32,
    p_cstr_info: *mut openjpeg::opj_codestream_info,
    p_marker_info: *mut opj_tcd_marker_info,
    mut p_manager: Option<&mut event::EventManager>,
) -> Result<u32, TcdError> {
    if (*p_tcd).cur_tp_num == 0 {
        (*p_tcd).tcd_tileno = p_tile_no;
        (*p_tcd).tcp = ((*(*p_tcd).cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);

        opj_tcd_dc_level_shift_encode(&mut *p_tcd);
        if opj_tcd_mct_encode(&mut *p_tcd).is_err() {
            return Err(TcdError::MctEncodeFailed);
        }
        if opj_tcd_dwt_encode(&mut *p_tcd).is_err() {
            return Err(TcdError::DwtEncodeFailed);
        }
        if opj_tcd_t1_encode(&mut *p_tcd).is_err() {
            return Err(TcdError::T1EncodeFailed);
        }
        opj_tcd_rate_allocate_encode(
            &mut *p_tcd,
            p_dest,
            p_max_length,
            p_cstr_info.as_mut(),
            p_manager.as_deref_mut(),
        );
    }

    if let Some(cstr_info) = p_cstr_info.as_mut() {
        cstr_info.index_write = 1;
    }

    opj_tcd_t2_encode(
        p_tcd,
        p_dest,
        p_max_length,
        p_cstr_info,
        p_marker_info,
        p_manager.as_deref_mut(),
    )
}

/// Original C function: `opj_tcd_decode_tile` (openjpeg/src/lib/openjp2/tcd.c:1545).
pub unsafe fn opj_tcd_decode_tile(
    p_tcd: *mut opj_tcd,
    win_x0: u32,
    win_y0: u32,
    win_x1: u32,
    win_y1: u32,
    numcomps_to_decode: u32,
    comps_indices: *const u32,
    p_src: *mut u8,
    p_max_length: u32,
    p_tile_no: u32,
    p_cstr_index: *mut openjpeg::opj_codestream_info_v2,
    mut p_manager: Option<&mut event::EventManager>,
) -> Result<(), TcdError> {
    let p_manager_raw = p_manager.as_deref_mut().map_or(ptr::null_mut(), |manager| {
        manager as *mut event::EventManager
    });

    (*p_tcd).tcd_tileno = p_tile_no;
    (*p_tcd).tcp = ((*(*p_tcd).cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    (*p_tcd).win_x0 = win_x0;
    (*p_tcd).win_y0 = win_y0;
    (*p_tcd).win_x1 = win_x1;
    (*p_tcd).win_y1 = win_y1;
    (*p_tcd).whole_tile_decoding = true;

    (*p_tcd).used_component.clear();

    if numcomps_to_decode != 0 {
        (*p_tcd).used_component = vec![false; (*(*p_tcd).image).numcomps as usize];
        let mut compno = 0;
        while compno < numcomps_to_decode {
            (&mut (*p_tcd).used_component)[*comps_indices.add(compno as usize) as usize] = true;
            compno += 1;
        }
    }

    let tile = &*(*(*p_tcd).tcd_image).tiles;
    let image = &*(*p_tcd).image;
    let image_components = core::slice::from_raw_parts(
        image.comps as *const openjpeg::opj_image_comp,
        image.numcomps as usize,
    );

    let mut compno = 0;
    while compno < (*(*p_tcd).image).numcomps {
        if !(*p_tcd).used_component.is_empty() && !(&(*p_tcd).used_component)[compno as usize] {
            compno += 1;
            continue;
        }
        if !opj_tcd_is_whole_tilecomp_decoding(
            &tile.comps[compno as usize],
            &image_components[compno as usize],
            (*p_tcd).win_x0,
            (*p_tcd).win_y0,
            (*p_tcd).win_x1,
            (*p_tcd).win_y1,
        ) {
            (*p_tcd).whole_tile_decoding = false;
            break;
        }
        compno += 1;
    }

    if (*p_tcd).whole_tile_decoding {
        compno = 0;
        while compno < (*(*p_tcd).image).numcomps {
            let tilec = (&mut (*(*(*p_tcd).tcd_image).tiles).comps)
                .as_mut_ptr()
                .add(compno as usize);
            let l_res = (*tilec)
                .resolutions
                .add(((*tilec).minimum_num_resolutions - 1) as usize);
            if !(*p_tcd).used_component.is_empty() && !(&(*p_tcd).used_component)[compno as usize] {
                compno += 1;
                continue;
            }
            let res_w = ((*l_res).x1 - (*l_res).x0) as usize;
            let res_h = ((*l_res).y1 - (*l_res).y0) as usize;
            if res_h > 0 && res_w > usize::MAX / res_h {
                event::opj_event_msg(
                    p_manager_raw,
                    event::EventKind::Error,
                    c"Size of tile data exceeds system limits\n",
                );
                return Err(TcdError::TileDataSizeExceedsSystemLimits);
            }
            let mut l_data_size = res_w * res_h;
            if l_data_size > usize::MAX / size_of::<u32>() {
                event::opj_event_msg(
                    p_manager_raw,
                    event::EventKind::Error,
                    c"Size of tile data exceeds system limits\n",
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
        while compno < (*(*p_tcd).image).numcomps {
            let tilec = (&mut (*(*(*p_tcd).tcd_image).tiles).comps)
                .as_mut_ptr()
                .add(compno as usize);
            let image_comp =
                ((*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            if !(*p_tcd).used_component.is_empty() && !(&(*p_tcd).used_component)[compno as usize] {
                compno += 1;
                continue;
            }

            (*tilec).win_x0 = opj_intmath::opj_uint_max(
                (*tilec).x0 as u32,
                opj_intmath::opj_uint_ceildiv((*p_tcd).win_x0, (*image_comp).dx),
            );
            (*tilec).win_y0 = opj_intmath::opj_uint_max(
                (*tilec).y0 as u32,
                opj_intmath::opj_uint_ceildiv((*p_tcd).win_y0, (*image_comp).dy),
            );
            (*tilec).win_x1 = opj_intmath::opj_uint_min(
                (*tilec).x1 as u32,
                opj_intmath::opj_uint_ceildiv((*p_tcd).win_x1, (*image_comp).dx),
            );
            (*tilec).win_y1 = opj_intmath::opj_uint_min(
                (*tilec).y1 as u32,
                opj_intmath::opj_uint_ceildiv((*p_tcd).win_y1, (*image_comp).dy),
            );
            if (*tilec).win_x1 < (*tilec).win_x0 || (*tilec).win_y1 < (*tilec).win_y0 {
                event::opj_event_msg(
                    p_manager_raw,
                    event::EventKind::Error,
                    c"Invalid tilec->win_xxx values\n",
                );
                return Err(TcdError::InvalidTileWindow);
            }

            let mut resno = 0;
            while resno < (*tilec).numresolutions {
                let res = (*tilec).resolutions.add(resno as usize);
                let shift = (*tilec).numresolutions - 1 - resno;
                (*res).win_x0 = opj_intmath::opj_uint_ceildivpow2((*tilec).win_x0, shift);
                (*res).win_y0 = opj_intmath::opj_uint_ceildivpow2((*tilec).win_y0, shift);
                (*res).win_x1 = opj_intmath::opj_uint_ceildivpow2((*tilec).win_x1, shift);
                (*res).win_y1 = opj_intmath::opj_uint_ceildivpow2((*tilec).win_y1, shift);
                resno += 1;
            }
            compno += 1;
        }
    }

    if opj_tcd_t2_decode(
        p_tcd,
        p_src,
        p_max_length,
        p_cstr_index,
        p_manager.as_deref_mut(),
    )
    .is_err()
    {
        return Err(TcdError::T2DecodeFailed);
    }
    if opj_tcd_t1_decode(p_tcd, p_manager.as_deref_mut()).is_err() {
        return Err(TcdError::T1DecodeFailed);
    }

    if !(*p_tcd).whole_tile_decoding {
        compno = 0;
        while compno < (*(*p_tcd).image).numcomps {
            let tilec = (&mut (*(*(*p_tcd).tcd_image).tiles).comps)
                .as_mut_ptr()
                .add(compno as usize);
            let image_comp =
                ((*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            let res = (*tilec)
                .resolutions
                .add((*image_comp).resno_decoded as usize);
            let w = ((*res).win_x1 - (*res).win_x0) as usize;
            let h = ((*res).win_y1 - (*res).win_y0) as usize;

            (*tilec).data_win_storage.clear();
            (*tilec).data_win = ptr::null_mut();

            if !(*p_tcd).used_component.is_empty() && !(&(*p_tcd).used_component)[compno as usize] {
                compno += 1;
                continue;
            }
            if w > 0 && h > 0 {
                if w > usize::MAX / h {
                    event::opj_event_msg(
                        p_manager_raw,
                        event::EventKind::Error,
                        c"Size of tile data exceeds system limits\n",
                    );
                    return Err(TcdError::TileDataSizeExceedsSystemLimits);
                }
                let l_data_size = w * h;
                if l_data_size > usize::MAX / size_of::<i32>() {
                    event::opj_event_msg(
                        p_manager_raw,
                        event::EventKind::Error,
                        c"Size of tile data exceeds system limits\n",
                    );
                    return Err(TcdError::TileDataSizeExceedsSystemLimits);
                }
                (*tilec).data_win_storage = vec![0; l_data_size];
                (*tilec).data_win = (*tilec).data_win_storage.as_mut_ptr();
                if (*tilec).data_win.is_null() {
                    event::opj_event_msg(
                        p_manager_raw,
                        event::EventKind::Error,
                        c"Size of tile data exceeds system limits\n",
                    );
                    return Err(TcdError::TileDataSizeExceedsSystemLimits);
                }
            }
            compno += 1;
        }
    }

    if opj_tcd_dwt_decode(&mut *p_tcd).is_err() {
        return Err(TcdError::DwtDecodeFailed);
    }
    if !opj_tcd_mct_decode(p_tcd, p_manager.as_deref_mut()) {
        return Err(TcdError::MctDecodeFailed);
    }
    opj_tcd_dc_level_shift_decode(&mut *p_tcd);

    Ok(())
}

/// Original C function: `opj_tcd_update_tile_data` (openjpeg/src/lib/openjp2/tcd.c:1799).
///
/// # Safety
///
/// `p_tcd` must contain valid image/TCD tile pointers, valid image component
/// storage, and each referenced tile-component data/data-window buffer must be
/// readable for the decoded tile geometry.
pub unsafe fn opj_tcd_update_tile_data(p_tcd: &opj_tcd, p_dest: &mut [u8]) -> Result<(), TcdError> {
    let l_data_size = opj_tcd_get_decoded_tile_size(p_tcd, true)?;
    if l_data_size as usize > p_dest.len() {
        return Err(TcdError::DecodedTileDataTooSmall {
            required: l_data_size,
            actual: p_dest.len(),
        });
    }

    let image = &*p_tcd.image;
    let tile = &*(*p_tcd.tcd_image).tiles;
    let image_components = core::slice::from_raw_parts(
        image.comps as *const openjpeg::opj_image_comp,
        image.numcomps as usize,
    );
    let mut dest_offset = 0usize;

    for (l_img_comp, l_tilec) in image_components.iter().zip(tile.comps.iter()) {
        let mut l_size_comp = l_img_comp.prec >> 3;
        let l_remaining = l_img_comp.prec & 7;
        let l_res = l_tilec.resolutions.add(l_img_comp.resno_decoded as usize);
        let (l_width, l_height, l_stride, l_src_data) = if p_tcd.whole_tile_decoding {
            let l_width = ((*l_res).x1 - (*l_res).x0) as u32;
            let l_height = ((*l_res).y1 - (*l_res).y0) as u32;
            let full_res = l_tilec
                .resolutions
                .add((l_tilec.minimum_num_resolutions - 1) as usize);
            (
                l_width,
                l_height,
                ((*full_res).x1 - (*full_res).x0) as u32 - l_width,
                l_tilec.data,
            )
        } else {
            (
                (*l_res).win_x1 - (*l_res).win_x0,
                (*l_res).win_y1 - (*l_res).win_y0,
                0,
                l_tilec.data_win,
            )
        };

        if l_remaining != 0 {
            l_size_comp += 1;
        }
        if l_size_comp == 3 {
            l_size_comp = 4;
        }

        if l_size_comp == 1 {
            let mut l_src_ptr = l_src_data;
            let mut j = 0;
            while j < l_height {
                let mut k = 0;
                while k < l_width {
                    p_dest[dest_offset] = if l_img_comp.sgnd != 0 {
                        *l_src_ptr as i8
                    } else {
                        (*l_src_ptr & 0xff) as i8
                    } as u8;
                    dest_offset += 1;
                    l_src_ptr = l_src_ptr.add(1);
                    k += 1;
                }
                l_src_ptr = l_src_ptr.add(l_stride as usize);
                j += 1;
            }
        } else if l_size_comp == 2 {
            let mut l_src_ptr = l_src_data;
            let mut j = 0;
            while j < l_height {
                let mut k = 0;
                while k < l_width {
                    let bytes = if l_img_comp.sgnd != 0 {
                        (*l_src_ptr as i16).to_ne_bytes()
                    } else {
                        ((*l_src_ptr & 0xffff) as i16).to_ne_bytes()
                    };
                    p_dest[dest_offset..dest_offset + size_of::<i16>()].copy_from_slice(&bytes);
                    dest_offset += size_of::<i16>();
                    l_src_ptr = l_src_ptr.add(1);
                    k += 1;
                }
                l_src_ptr = l_src_ptr.add(l_stride as usize);
                j += 1;
            }
        } else if l_size_comp == 4 {
            let mut l_src_ptr = l_src_data;
            let mut j = 0;
            while j < l_height {
                let row = core::slice::from_raw_parts(l_src_ptr, l_width as usize);
                for sample in row {
                    let bytes = sample.to_ne_bytes();
                    p_dest[dest_offset..dest_offset + size_of::<i32>()].copy_from_slice(&bytes);
                    dest_offset += size_of::<i32>();
                }
                l_src_ptr = l_src_ptr.add((l_width + l_stride) as usize);
                j += 1;
            }
        }
    }

    Ok(())
}

/// Original C function: `opj_tcd_free_tile` (openjpeg/src/lib/openjp2/tcd.c:1922).
pub unsafe fn opj_tcd_free_tile(p_tcd: *mut opj_tcd) {
    if p_tcd.is_null() || (*p_tcd).tcd_image.is_null() {
        return;
    }

    let l_tile = (*(*p_tcd).tcd_image).tiles;
    if l_tile.is_null() {
        return;
    }

    let mut l_tile_comp = (&mut (*l_tile).comps).as_mut_ptr();
    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        let mut l_res = (*l_tile_comp).resolutions;
        if !l_res.is_null() {
            let l_nb_resolutions =
                (*l_tile_comp).resolutions_size / size_of::<opj_tcd_resolution>() as u32;
            let mut resno = 0;
            while resno < l_nb_resolutions {
                let mut l_band = (*l_res).bands.as_mut_ptr();
                let mut bandno = 0;
                while bandno < 3 {
                    let mut l_precinct = (*l_band).precincts;
                    if !l_precinct.is_null() {
                        let l_nb_precincts =
                            (*l_band).precincts_data_size / size_of::<opj_tcd_precinct>() as u32;
                        let mut precno = 0;
                        while precno < l_nb_precincts {
                            (*l_precinct).incltree = None;
                            (*l_precinct).imsbtree = None;
                            if (*p_tcd).m_is_decoder {
                                opj_tcd_code_block_dec_deallocate(l_precinct);
                            } else {
                                opj_tcd_code_block_enc_deallocate(l_precinct);
                            }
                            l_precinct = l_precinct.add(1);
                            precno += 1;
                        }

                        (*l_band).precincts_storage.clear();
                        (*l_band).precincts = ptr::null_mut();
                        (*l_band).precincts_data_size = 0;
                    }
                    l_band = l_band.add(1);
                    bandno += 1;
                }
                l_res = l_res.add(1);
                resno += 1;
            }

            (*l_tile_comp).resolutions_storage.clear();
            (*l_tile_comp).resolutions = ptr::null_mut();
            (*l_tile_comp).resolutions_size = 0;
        }

        if (*l_tile_comp).owns_data && !(*l_tile_comp).data.is_null() {
            (*l_tile_comp).data_storage.clear();
            (*l_tile_comp).data = ptr::null_mut();
            (*l_tile_comp).owns_data = false;
            (*l_tile_comp).data_size = 0;
            (*l_tile_comp).data_size_needed = 0;
        }

        (*l_tile_comp).data_win_storage.clear();
        (*l_tile_comp).data_win = ptr::null_mut();
        l_tile_comp = l_tile_comp.add(1);
        compno += 1;
    }

    (*l_tile).comps.clear();
    drop(Box::from_raw((*(*p_tcd).tcd_image).tiles));
    (*(*p_tcd).tcd_image).tiles = ptr::null_mut();
}

/// Original C function: `opj_tcd_t2_decode` (openjpeg/src/lib/openjp2/tcd.c:2009).
pub unsafe fn opj_tcd_t2_decode(
    p_tcd: *mut opj_tcd,
    p_src_data: *mut u8,
    p_max_src_size: u32,
    p_cstr_index: *mut openjpeg::opj_codestream_info_v2,
    p_manager: Option<&mut event::EventManager>,
) -> Result<u32, TcdError> {
    let mut l_t2 = t2::opj_t2_create((*p_tcd).image, (*p_tcd).cp);

    t2::opj_t2_decode_packets(
        p_tcd,
        &mut l_t2,
        (*p_tcd).tcd_tileno,
        (*(*p_tcd).tcd_image).tiles,
        p_src_data,
        p_max_src_size,
        p_cstr_index,
        p_manager,
    )
    .map_err(|_| TcdError::T2DecodeFailed)
}

/// Original C function: `opj_tcd_t1_decode` (openjpeg/src/lib/openjp2/tcd.c:2044).
pub unsafe fn opj_tcd_t1_decode(
    p_tcd: *mut opj_tcd,
    mut p_manager: Option<&mut event::EventManager>,
) -> Result<(), TcdError> {
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tile_comp = (&mut (*l_tile).comps).as_mut_ptr();
    let mut l_tccp = (*(*p_tcd).tcp).tccps as *mut j2k::opj_tccp;
    let mut decode_ok = true;
    let mut check_pterm = false;
    let p_manager_mutex = thread::opj_mutex_create(());

    if (*(*p_tcd).tcp).num_layers_to_decode == (*(*p_tcd).tcp).numlayers
        && ((*l_tccp).cblksty & J2K_CCP_CBLKSTY_PTERM) != 0
    {
        check_pterm = true;
    }

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        if !(*p_tcd).used_component.is_empty() && !(&(*p_tcd).used_component)[compno as usize] {
            l_tile_comp = l_tile_comp.add(1);
            l_tccp = l_tccp.add(1);
            compno += 1;
            continue;
        }

        t1::opj_t1_decode_cblks(
            p_tcd,
            &mut decode_ok,
            l_tile_comp,
            l_tccp,
            p_manager.as_deref_mut(),
            p_manager_mutex,
            check_pterm,
        );
        if !decode_ok {
            break;
        }

        l_tile_comp = l_tile_comp.add(1);
        l_tccp = l_tccp.add(1);
        compno += 1;
    }

    thread::opj_thread_pool_wait_completion((*p_tcd).thread_pool.map(|tp| tp.as_ref()), 0);
    if p_manager_mutex.is_some() {
        thread::opj_mutex_destroy(p_manager_mutex);
    }
    if decode_ok {
        Ok(())
    } else {
        Err(TcdError::T1DecodeFailed)
    }
}

/// Original C function: `opj_tcd_dwt_decode` (openjpeg/src/lib/openjp2/tcd.c:2083).
///
/// # Safety
///
/// `p_tcd` must contain valid TCP/TCD/image pointers, and each selected tile
/// component must satisfy the raw-buffer invariants required by the lower DWT
/// decode routines.
pub unsafe fn opj_tcd_dwt_decode(p_tcd: &mut opj_tcd) -> Result<(), TcdError> {
    let p_tcd_ptr = p_tcd as *mut opj_tcd;
    let l_tile = (*p_tcd.tcd_image).tiles;
    let mut l_tile_comp = (&mut (*l_tile).comps).as_mut_ptr();
    let mut l_tccp = (*p_tcd.tcp).tccps as *mut j2k::opj_tccp;
    let mut l_img_comp = (*p_tcd.image).comps as *mut openjpeg::opj_image_comp;

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        if !p_tcd.used_component.is_empty() && !(&p_tcd.used_component)[compno as usize] {
            l_tile_comp = l_tile_comp.add(1);
            l_img_comp = l_img_comp.add(1);
            l_tccp = l_tccp.add(1);
            compno += 1;
            continue;
        }

        if (*l_tccp).qmfbid == 1 {
            if dwt::opj_dwt_decode(p_tcd_ptr, l_tile_comp, (*l_img_comp).resno_decoded + 1).is_err()
            {
                return Err(TcdError::DwtDecodeFailed);
            }
        } else if dwt::opj_dwt_decode_real(p_tcd_ptr, l_tile_comp, (*l_img_comp).resno_decoded + 1)
            .is_err()
        {
            return Err(TcdError::DwtDecodeFailed);
        }

        l_tile_comp = l_tile_comp.add(1);
        l_img_comp = l_img_comp.add(1);
        l_tccp = l_tccp.add(1);
        compno += 1;
    }

    Ok(())
}

/// Original C function: `opj_tcd_mct_decode` (openjpeg/src/lib/openjp2/tcd.c:2114).
pub unsafe fn opj_tcd_mct_decode(
    p_tcd: *mut opj_tcd,
    p_manager: Option<&mut event::EventManager>,
) -> bool {
    let p_manager_raw = p_manager.map_or(ptr::null_mut(), |manager| {
        manager as *mut event::EventManager
    });
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let l_tcp = (*p_tcd).tcp;
    let mut l_tile_comp = (&mut (*l_tile).comps).as_mut_ptr();

    if (*l_tcp).mct == 0 || !(*p_tcd).used_component.is_empty() {
        return true;
    }

    let l_samples = if (*p_tcd).whole_tile_decoding {
        let res_comp0 = (*(&mut (*l_tile).comps).as_mut_ptr())
            .resolutions
            .add((*l_tile_comp).minimum_num_resolutions as usize - 1);
        let samples = ((*res_comp0).x1 - (*res_comp0).x0) as usize
            * ((*res_comp0).y1 - (*res_comp0).y0) as usize;
        if (*l_tile).numcomps >= 3 {
            if (*l_tile_comp).minimum_num_resolutions
                != (*(&mut (*l_tile).comps).as_mut_ptr().add(1)).minimum_num_resolutions
                || (*l_tile_comp).minimum_num_resolutions
                    != (*(&mut (*l_tile).comps).as_mut_ptr().add(2)).minimum_num_resolutions
            {
                event::opj_event_msg(
                    p_manager_raw,
                    event::EventKind::Error,
                    c"Tiles don't all have the same dimension. Skip the MCT step.\n",
                );
                return false;
            }
            let res_comp1 = (*(&mut (*l_tile).comps).as_mut_ptr().add(1))
                .resolutions
                .add((*l_tile_comp).minimum_num_resolutions as usize - 1);
            let res_comp2 = (*(&mut (*l_tile).comps).as_mut_ptr().add(2))
                .resolutions
                .add((*l_tile_comp).minimum_num_resolutions as usize - 1);
            let img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;
            if (*img_comp).resno_decoded != (*img_comp.add(1)).resno_decoded
                || (*img_comp).resno_decoded != (*img_comp.add(2)).resno_decoded
                || ((*res_comp1).x1 - (*res_comp1).x0) as usize
                    * ((*res_comp1).y1 - (*res_comp1).y0) as usize
                    != samples
                || ((*res_comp2).x1 - (*res_comp2).x0) as usize
                    * ((*res_comp2).y1 - (*res_comp2).y0) as usize
                    != samples
            {
                event::opj_event_msg(
                    p_manager_raw,
                    event::EventKind::Error,
                    c"Tiles don't all have the same dimension. Skip the MCT step.\n",
                );
                return false;
            }
        }
        samples
    } else {
        let img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;
        let res_comp0 = (*(&mut (*l_tile).comps).as_mut_ptr())
            .resolutions
            .add((*img_comp).resno_decoded as usize);
        let samples = ((*res_comp0).win_x1 - (*res_comp0).win_x0) as usize
            * ((*res_comp0).win_y1 - (*res_comp0).win_y0) as usize;
        if (*l_tile).numcomps >= 3 {
            let res_comp1 = (*(&mut (*l_tile).comps).as_mut_ptr().add(1))
                .resolutions
                .add((*img_comp.add(1)).resno_decoded as usize);
            let res_comp2 = (*(&mut (*l_tile).comps).as_mut_ptr().add(2))
                .resolutions
                .add((*img_comp.add(2)).resno_decoded as usize);
            if (*img_comp).resno_decoded != (*img_comp.add(1)).resno_decoded
                || (*img_comp).resno_decoded != (*img_comp.add(2)).resno_decoded
                || ((*res_comp1).win_x1 - (*res_comp1).win_x0) as usize
                    * ((*res_comp1).win_y1 - (*res_comp1).win_y0) as usize
                    != samples
                || ((*res_comp2).win_x1 - (*res_comp2).win_x0) as usize
                    * ((*res_comp2).win_y1 - (*res_comp2).win_y0) as usize
                    != samples
            {
                event::opj_event_msg(
                    p_manager_raw,
                    event::EventKind::Error,
                    c"Tiles don't all have the same dimension. Skip the MCT step.\n",
                );
                return false;
            }
        }
        samples
    };

    if (*l_tile).numcomps >= 3 {
        if (*l_tcp).mct == 2 {
            if (*l_tcp).m_mct_decoding_matrix.is_null() {
                return true;
            }
            let l_decoding_matrix = core::slice::from_raw_parts(
                (*l_tcp).m_mct_decoding_matrix as *const f32,
                ((*l_tile).numcomps as usize) * ((*l_tile).numcomps as usize),
            );
            let mut l_data = Vec::<&mut [f32]>::with_capacity((*l_tile).numcomps as usize);
            let mut i = 0;
            while i < (*l_tile).numcomps {
                let component_data = if (*p_tcd).whole_tile_decoding {
                    core::slice::from_raw_parts_mut((*l_tile_comp).data as *mut f32, l_samples)
                } else {
                    core::slice::from_raw_parts_mut((*l_tile_comp).data_win as *mut f32, l_samples)
                };
                l_data.push(component_data);
                l_tile_comp = l_tile_comp.add(1);
                i += 1;
            }
            if mct::opj_mct_decode_custom(l_decoding_matrix, &mut l_data, l_samples).is_err() {
                return false;
            }
        } else {
            let tccps = (*l_tcp).tccps as *mut j2k::opj_tccp;
            if (*tccps).qmfbid == 1 {
                if (*p_tcd).whole_tile_decoding {
                    mct::opj_mct_decode(
                        core::slice::from_raw_parts_mut(
                            (*(&mut (*l_tile).comps).as_mut_ptr().add(0)).data,
                            l_samples,
                        ),
                        core::slice::from_raw_parts_mut(
                            (*(&mut (*l_tile).comps).as_mut_ptr().add(1)).data,
                            l_samples,
                        ),
                        core::slice::from_raw_parts_mut(
                            (*(&mut (*l_tile).comps).as_mut_ptr().add(2)).data,
                            l_samples,
                        ),
                    );
                } else {
                    mct::opj_mct_decode(
                        core::slice::from_raw_parts_mut(
                            (*(&mut (*l_tile).comps).as_mut_ptr().add(0)).data_win,
                            l_samples,
                        ),
                        core::slice::from_raw_parts_mut(
                            (*(&mut (*l_tile).comps).as_mut_ptr().add(1)).data_win,
                            l_samples,
                        ),
                        core::slice::from_raw_parts_mut(
                            (*(&mut (*l_tile).comps).as_mut_ptr().add(2)).data_win,
                            l_samples,
                        ),
                    );
                }
            } else if (*p_tcd).whole_tile_decoding {
                mct::opj_mct_decode_real(
                    core::slice::from_raw_parts_mut(
                        (*(&mut (*l_tile).comps).as_mut_ptr().add(0)).data as *mut f32,
                        l_samples,
                    ),
                    core::slice::from_raw_parts_mut(
                        (*(&mut (*l_tile).comps).as_mut_ptr().add(1)).data as *mut f32,
                        l_samples,
                    ),
                    core::slice::from_raw_parts_mut(
                        (*(&mut (*l_tile).comps).as_mut_ptr().add(2)).data as *mut f32,
                        l_samples,
                    ),
                );
            } else {
                mct::opj_mct_decode_real(
                    core::slice::from_raw_parts_mut(
                        (*(&mut (*l_tile).comps).as_mut_ptr().add(0)).data_win as *mut f32,
                        l_samples,
                    ),
                    core::slice::from_raw_parts_mut(
                        (*(&mut (*l_tile).comps).as_mut_ptr().add(1)).data_win as *mut f32,
                        l_samples,
                    ),
                    core::slice::from_raw_parts_mut(
                        (*(&mut (*l_tile).comps).as_mut_ptr().add(2)).data_win as *mut f32,
                        l_samples,
                    ),
                );
            }
        }
    } else {
        event::opj_event_msg(
            p_manager_raw,
            event::EventKind::Error,
            c"Number of components is inconsistent with a MCT. Skip the MCT step.\n",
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
pub unsafe fn opj_tcd_dc_level_shift_decode(p_tcd: &mut opj_tcd) {
    let l_tile = (*p_tcd.tcd_image).tiles;
    let mut l_tile_comp = (&mut (*l_tile).comps).as_mut_ptr();
    let mut l_tccp = (*p_tcd.tcp).tccps as *mut j2k::opj_tccp;
    let mut l_img_comp = (*p_tcd.image).comps as *mut openjpeg::opj_image_comp;

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        if !p_tcd.used_component.is_empty() && !(&p_tcd.used_component)[compno as usize] {
            l_img_comp = l_img_comp.add(1);
            l_tccp = l_tccp.add(1);
            l_tile_comp = l_tile_comp.add(1);
            compno += 1;
            continue;
        }

        let l_res = (*l_tile_comp)
            .resolutions
            .add((*l_img_comp).resno_decoded as usize);
        let (l_width, l_height, l_stride, mut l_current_ptr) = if !p_tcd.whole_tile_decoding {
            (
                (*l_res).win_x1 - (*l_res).win_x0,
                (*l_res).win_y1 - (*l_res).win_y0,
                0,
                (*l_tile_comp).data_win,
            )
        } else {
            let full_res = (*l_tile_comp)
                .resolutions
                .add(((*l_tile_comp).minimum_num_resolutions - 1) as usize);
            let width = ((*l_res).x1 - (*l_res).x0) as u32;
            (
                width,
                ((*l_res).y1 - (*l_res).y0) as u32,
                ((*full_res).x1 - (*full_res).x0) as u32 - width,
                (*l_tile_comp).data,
            )
        };

        let (l_min, l_max) = if (*l_img_comp).sgnd != 0 {
            (
                -(1i32 << ((*l_img_comp).prec - 1)),
                (1i32 << ((*l_img_comp).prec - 1)) - 1,
            )
        } else {
            (0, ((1u32 << (*l_img_comp).prec) - 1) as i32)
        };

        if l_width != 0 && l_height != 0 {
            let mut j = 0;
            while j < l_height {
                let mut i = 0;
                while i < l_width {
                    if (*l_tccp).qmfbid == 1 {
                        *l_current_ptr = opj_intmath::opj_int_clamp(
                            (*l_current_ptr).wrapping_add((*l_tccp).m_dc_level_shift),
                            l_min,
                            l_max,
                        );
                    } else {
                        let l_value = *(l_current_ptr as *mut f32);
                        if l_value > i32::MAX as f32 {
                            *l_current_ptr = l_max;
                        } else if l_value < i32::MIN as f32 {
                            *l_current_ptr = l_min;
                        } else {
                            let l_value_int = l_value.round() as i64;
                            *l_current_ptr = opj_intmath::opj_int64_clamp(
                                l_value_int + (*l_tccp).m_dc_level_shift as i64,
                                l_min as i64,
                                l_max as i64,
                            ) as i32;
                        }
                    }
                    l_current_ptr = l_current_ptr.add(1);
                    i += 1;
                }
                l_current_ptr = l_current_ptr.add(l_stride as usize);
                j += 1;
            }
        }

        l_img_comp = l_img_comp.add(1);
        l_tccp = l_tccp.add(1);
        l_tile_comp = l_tile_comp.add(1);
        compno += 1;
    }
}

/// Original C function: `opj_tcd_code_block_dec_deallocate` (openjpeg/src/lib/openjp2/tcd.c:2361).
pub unsafe fn opj_tcd_code_block_dec_deallocate(p_precinct: *mut opj_tcd_precinct) {
    let mut l_code_block = match (*p_precinct).cblks {
        TcdCblks::Dec(cblks) => cblks,
        _ => ptr::null_mut(),
    };
    if !l_code_block.is_null() {
        let l_nb_code_blocks = (*p_precinct).block_size / size_of::<opj_tcd_cblk_dec>() as u32;
        let mut cblkno = 0;
        while cblkno < l_nb_code_blocks {
            if !(*l_code_block).segs.is_null() {
                (*l_code_block).segs_storage.clear();
                (*l_code_block).segs = ptr::null_mut();
                (*l_code_block).m_current_max_segs = 0;
            }

            if !(*l_code_block).chunks.is_null() {
                (*l_code_block).chunks_storage.clear();
                (*l_code_block).chunks = ptr::null_mut();
                (*l_code_block).numchunksalloc = 0;
            }

            (*l_code_block).decoded_data_storage.clear();
            (*l_code_block).decoded_data = ptr::null_mut();

            l_code_block = l_code_block.add(1);
            cblkno += 1;
        }

        (*p_precinct).cblks_dec_storage.clear();
        (*p_precinct).cblks = TcdCblks::None;
        (*p_precinct).block_size = 0;
    }
}

/// Original C function: `opj_tcd_code_block_enc_deallocate` (openjpeg/src/lib/openjp2/tcd.c:2403).
pub unsafe fn opj_tcd_code_block_enc_deallocate(p_precinct: *mut opj_tcd_precinct) {
    let mut l_code_block = match (*p_precinct).cblks {
        TcdCblks::Enc(cblks) => cblks,
        _ => ptr::null_mut(),
    };
    if !l_code_block.is_null() {
        let l_nb_code_blocks = (*p_precinct).block_size / size_of::<opj_tcd_cblk_enc>() as u32;
        let mut cblkno = 0;
        while cblkno < l_nb_code_blocks {
            if !(*l_code_block).data.is_null() {
                (*l_code_block).data_storage.clear();
                (*l_code_block).data = ptr::null_mut();
                (*l_code_block).data_size = 0;
            }

            if !(*l_code_block).layers.is_null() {
                (*l_code_block).layers_storage.clear();
                (*l_code_block).layers = ptr::null_mut();
            }

            if !(*l_code_block).passes.is_null() {
                (*l_code_block).passes_storage.clear();
                (*l_code_block).passes = ptr::null_mut();
            }
            l_code_block = l_code_block.add(1);
            cblkno += 1;
        }

        (*p_precinct).cblks_enc_storage.clear();
        (*p_precinct).cblks = TcdCblks::None;
        (*p_precinct).block_size = 0;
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
pub unsafe fn opj_tcd_get_encoder_input_buffer_size(p_tcd: &opj_tcd) -> usize {
    let mut l_data_size = 0usize;
    let image = &*p_tcd.image;
    let tile = &*(*p_tcd.tcd_image).tiles;
    let image_components = core::slice::from_raw_parts(
        image.comps as *const openjpeg::opj_image_comp,
        image.numcomps as usize,
    );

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
pub unsafe fn opj_tcd_dc_level_shift_encode(p_tcd: &mut opj_tcd) {
    let l_tile = (*p_tcd.tcd_image).tiles;
    let mut l_tile_comp = (&mut (*l_tile).comps).as_mut_ptr();
    let mut l_tccp = (*p_tcd.tcp).tccps as *mut j2k::opj_tccp;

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

/// Original C function: `opj_tcd_mct_encode` (openjpeg/src/lib/openjp2/tcd.c:2507).
///
/// # Safety
///
/// `p_tcd` must contain valid TCP/TCD tile pointers, and tile-component sample
/// buffers must be valid for the tile geometry used to build MCT input slices.
pub unsafe fn opj_tcd_mct_encode(p_tcd: &mut opj_tcd) -> Result<(), TcdError> {
    let l_tile = (*p_tcd.tcd_image).tiles;
    let mut l_tile_comp = (&mut (*l_tile).comps).as_mut_ptr();
    let samples = ((*l_tile_comp).x1 - (*l_tile_comp).x0) as usize
        * ((*l_tile_comp).y1 - (*l_tile_comp).y0) as usize;
    let l_tcp = p_tcd.tcp;

    if (*p_tcd.tcp).mct == 0 {
        return Ok(());
    }

    if (*p_tcd.tcp).mct == 2 {
        if (*p_tcd.tcp).m_mct_coding_matrix.is_null() {
            return Ok(());
        }

        let l_coding_matrix = core::slice::from_raw_parts(
            (*p_tcd.tcp).m_mct_coding_matrix as *const f32,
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
    } else if (*((*l_tcp).tccps as *mut j2k::opj_tccp)).qmfbid == 0 {
        mct::opj_mct_encode_real(
            core::slice::from_raw_parts_mut(
                (*(&mut (*l_tile).comps).as_mut_ptr().add(0)).data as *mut f32,
                samples,
            ),
            core::slice::from_raw_parts_mut(
                (*(&mut (*l_tile).comps).as_mut_ptr().add(1)).data as *mut f32,
                samples,
            ),
            core::slice::from_raw_parts_mut(
                (*(&mut (*l_tile).comps).as_mut_ptr().add(2)).data as *mut f32,
                samples,
            ),
        );
    } else {
        mct::opj_mct_encode(
            core::slice::from_raw_parts_mut(
                (*(&mut (*l_tile).comps).as_mut_ptr().add(0)).data,
                samples,
            ),
            core::slice::from_raw_parts_mut(
                (*(&mut (*l_tile).comps).as_mut_ptr().add(1)).data,
                samples,
            ),
            core::slice::from_raw_parts_mut(
                (*(&mut (*l_tile).comps).as_mut_ptr().add(2)).data,
                samples,
            ),
        );
    }

    Ok(())
}

/// Original C function: `opj_tcd_dwt_encode` (openjpeg/src/lib/openjp2/tcd.c:2565).
///
/// # Safety
///
/// `p_tcd` must contain valid TCP/TCD tile pointers, and each tile component
/// must satisfy the raw-buffer invariants required by the lower DWT routines.
pub unsafe fn opj_tcd_dwt_encode(p_tcd: &mut opj_tcd) -> Result<(), TcdError> {
    let p_tcd_ptr = p_tcd as *mut opj_tcd;
    let l_tile = (*p_tcd.tcd_image).tiles;
    let mut l_tile_comp = (&mut (*(*p_tcd.tcd_image).tiles).comps).as_mut_ptr();
    let mut l_tccp = (*p_tcd.tcp).tccps as *mut j2k::opj_tccp;

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        if (*l_tccp).qmfbid == 1 {
            if dwt::opj_dwt_encode(p_tcd_ptr, l_tile_comp).is_err() {
                return Err(TcdError::DwtEncodeFailed);
            }
        } else if (*l_tccp).qmfbid == 0 && dwt::opj_dwt_encode_real(p_tcd_ptr, l_tile_comp).is_err()
        {
            return Err(TcdError::DwtEncodeFailed);
        }

        l_tile_comp = l_tile_comp.add(1);
        l_tccp = l_tccp.add(1);
        compno += 1;
    }

    Ok(())
}

/// Original C function: `opj_tcd_t1_encode` (openjpeg/src/lib/openjp2/tcd.c:2590).
///
/// # Safety
///
/// `p_tcd` must contain valid TCP/TCD/image pointers and tile code-block state
/// accepted by the lower T1 encoder.
pub unsafe fn opj_tcd_t1_encode(p_tcd: &mut opj_tcd) -> Result<(), TcdError> {
    let p_tcd_ptr = p_tcd as *mut opj_tcd;
    let l_tcp = p_tcd.tcp;
    let (l_mct_norms, l_mct_numcomps) = if (*l_tcp).mct == 1 {
        let tccps = (*l_tcp).tccps as *mut j2k::opj_tccp;
        if (*tccps).qmfbid == 0 {
            (mct::opj_mct_get_mct_norms_real().as_ptr(), 3)
        } else {
            (mct::opj_mct_get_mct_norms().as_ptr(), 3)
        }
    } else {
        ((*l_tcp).mct_norms as *const f64, (*p_tcd.image).numcomps)
    };

    if t1::opj_t1_encode_cblks(
        p_tcd_ptr,
        (*p_tcd.tcd_image).tiles,
        l_tcp,
        l_mct_norms as *const f64,
        l_mct_numcomps,
    ) {
        Ok(())
    } else {
        Err(TcdError::T1EncodeFailed)
    }
}

/// Original C function: `opj_tcd_t2_encode` (openjpeg/src/lib/openjp2/tcd.c:2616).
pub unsafe fn opj_tcd_t2_encode(
    p_tcd: *mut opj_tcd,
    p_dest_data: *mut u8,
    p_max_dest_size: u32,
    p_cstr_info: *mut openjpeg::opj_codestream_info,
    p_marker_info: *mut opj_tcd_marker_info,
    p_manager: Option<&mut event::EventManager>,
) -> Result<u32, TcdError> {
    let mut l_t2 = t2::opj_t2_create((*p_tcd).image, (*p_tcd).cp);

    t2::opj_t2_encode_packets(
        &mut l_t2,
        (*p_tcd).tcd_tileno,
        (*(*p_tcd).tcd_image).tiles,
        (*(*p_tcd).tcp).numlayers,
        p_dest_data,
        p_max_dest_size,
        p_cstr_info,
        p_marker_info,
        (*p_tcd).tp_num,
        (*p_tcd).tp_pos,
        (*p_tcd).cur_pino,
        t2::T2Mode::FinalPass,
        p_manager,
    )
    .map_err(|_| TcdError::T2EncodeFailed)
}

/// Original C function: `opj_tcd_rate_allocate_encode` (openjpeg/src/lib/openjp2/tcd.c:2657).
pub unsafe fn opj_tcd_rate_allocate_encode(
    p_tcd: &mut opj_tcd,
    p_dest_data: *mut u8,
    p_max_dest_size: u32,
    p_cstr_info: Option<&mut openjpeg::opj_codestream_info>,
    p_manager: Option<&mut event::EventManager>,
) {
    let l_cp = p_tcd.cp;

    let mut p_cstr_info = p_cstr_info;
    if let Some(cstr_info) = p_cstr_info.as_deref_mut() {
        cstr_info.index_write = 0;
    }

    let l_enc = &raw const (*l_cp).m_specific_param.m_enc;
    if (*l_enc).m_quality_layer_alloc_strategy
        == j2k::QualityLayerAllocationStrategy::RateDistortionRatio
        || (*l_enc).m_quality_layer_alloc_strategy
            == j2k::QualityLayerAllocationStrategy::FixedDistortionRatio
    {
        opj_tcd_rateallocate(p_tcd, p_dest_data, p_max_dest_size, p_cstr_info, p_manager);
    } else {
        opj_tcd_rateallocate_fixed(p_tcd);
    }
}

/// Original C function: `opj_tcd_copy_tile_data` (openjpeg/src/lib/openjp2/tcd.c:2687).
///
/// # Safety
///
/// `p_tcd` must contain valid image/TCD tile pointers, each tile component
/// destination buffer must be valid for its component sample count, and `p_src`
/// must contain the complete packed tile payload for those components.
pub unsafe fn opj_tcd_copy_tile_data(p_tcd: &mut opj_tcd, p_src: &[u8]) -> Result<(), TcdError> {
    let l_data_size = opj_tcd_get_encoder_input_buffer_size(p_tcd);
    if l_data_size != p_src.len() {
        return Err(TcdError::TileDataSizeMismatch {
            expected: l_data_size,
            actual: p_src.len(),
        });
    }

    let image = &*p_tcd.image;
    let tile = &mut *(*p_tcd.tcd_image).tiles;
    let image_components = core::slice::from_raw_parts(
        image.comps as *const openjpeg::opj_image_comp,
        image.numcomps as usize,
    );
    let mut src_offset = 0usize;

    for (l_img_comp, l_tilec) in image_components.iter().zip(tile.comps.iter_mut()) {
        let mut l_size_comp = l_img_comp.prec >> 3;
        let l_remaining = l_img_comp.prec & 7;
        let l_nb_elem = (l_tilec.x1 - l_tilec.x0) as usize * (l_tilec.y1 - l_tilec.y0) as usize;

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
                for (sample, dest_sample) in src.chunks_exact(size_of::<i16>()).zip(dest.iter_mut())
                {
                    *dest_sample = i16::from_ne_bytes([sample[0], sample[1]]) as i32;
                }
            } else {
                for (sample, dest_sample) in src.chunks_exact(size_of::<u16>()).zip(dest.iter_mut())
                {
                    *dest_sample = u16::from_ne_bytes([sample[0], sample[1]]) as i32;
                }
            }
            src_offset += l_nb_elem * size_of::<i16>();
        } else if l_size_comp == 4 {
            let src = &p_src[src_offset..src_offset + l_nb_elem * size_of::<i32>()];
            for (sample, dest_sample) in src.chunks_exact(size_of::<i32>()).zip(dest.iter_mut()) {
                *dest_sample = i32::from_ne_bytes([sample[0], sample[1], sample[2], sample[3]]);
            }
            src_offset += l_nb_elem * size_of::<i32>();
        }
    }

    Ok(())
}

/// Original C function: `opj_tcd_is_band_empty` (openjpeg/src/lib/openjp2/tcd.c:2775).
pub fn opj_tcd_is_band_empty(band: &opj_tcd_band) -> bool {
    (band.x1 - band.x0 == 0) || (band.y1 - band.y0 == 0)
}

/// Original C function: `opj_tcd_is_subband_area_of_interest` (openjpeg/src/lib/openjp2/tcd.c:2780).
pub unsafe fn opj_tcd_is_subband_area_of_interest(
    tcd: *mut opj_tcd,
    compno: u32,
    resno: u32,
    bandno: u32,
    band_x0: u32,
    band_y0: u32,
    band_x1: u32,
    band_y1: u32,
) -> bool {
    let tccp = ((*(*tcd).tcp).tccps as *mut j2k::opj_tccp).add(compno as usize);
    let filter_margin = if (*tccp).qmfbid == 1 { 2 } else { 3 };
    let tilec = (&mut (*(*(*tcd).tcd_image).tiles).comps)
        .as_mut_ptr()
        .add(compno as usize);
    let image_comp = ((*(*tcd).image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);

    let tcx0 = opj_intmath::opj_uint_max(
        (*tilec).x0 as u32,
        opj_intmath::opj_uint_ceildiv((*tcd).win_x0, (*image_comp).dx),
    );
    let tcy0 = opj_intmath::opj_uint_max(
        (*tilec).y0 as u32,
        opj_intmath::opj_uint_ceildiv((*tcd).win_y0, (*image_comp).dy),
    );
    let tcx1 = opj_intmath::opj_uint_min(
        (*tilec).x1 as u32,
        opj_intmath::opj_uint_ceildiv((*tcd).win_x1, (*image_comp).dx),
    );
    let tcy1 = opj_intmath::opj_uint_min(
        (*tilec).y1 as u32,
        opj_intmath::opj_uint_ceildiv((*tcd).win_y1, (*image_comp).dy),
    );
    let nb = if resno == 0 {
        (*tilec).numresolutions - 1
    } else {
        (*tilec).numresolutions - resno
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
        opj_intmath::opj_uint_ceildivpow2(tcx0 - threshold_x, nb)
    };
    let mut tby0 = if nb == 0 {
        tcy0
    } else if tcy0 <= threshold_y {
        0
    } else {
        opj_intmath::opj_uint_ceildivpow2(tcy0 - threshold_y, nb)
    };
    let mut tbx1 = if nb == 0 {
        tcx1
    } else if tcx1 <= threshold_x {
        0
    } else {
        opj_intmath::opj_uint_ceildivpow2(tcx1 - threshold_x, nb)
    };
    let mut tby1 = if nb == 0 {
        tcy1
    } else if tcy1 <= threshold_y {
        0
    } else {
        opj_intmath::opj_uint_ceildivpow2(tcy1 - threshold_y, nb)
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
    tbx1 = opj_intmath::opj_uint_adds(tbx1, filter_margin);
    tby1 = opj_intmath::opj_uint_adds(tby1, filter_margin);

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
    let tcx0 = opj_intmath::opj_uint_max(
        tilec.x0 as u32,
        opj_intmath::opj_uint_ceildiv(win_x0, image_comp.dx),
    );
    let tcy0 = opj_intmath::opj_uint_max(
        tilec.y0 as u32,
        opj_intmath::opj_uint_ceildiv(win_y0, image_comp.dy),
    );
    let tcx1 = opj_intmath::opj_uint_min(
        tilec.x1 as u32,
        opj_intmath::opj_uint_ceildiv(win_x1, image_comp.dx),
    );
    let tcy1 = opj_intmath::opj_uint_min(
        tilec.y1 as u32,
        opj_intmath::opj_uint_ceildiv(win_y1, image_comp.dy),
    );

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
