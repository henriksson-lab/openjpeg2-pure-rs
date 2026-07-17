use super::*;
use core::mem::size_of;
use core::ptr;

// Translation scaffold for OpenJPEG core module `tcd`.

const OPJ_TRUE: i32 = 1;
const OPJ_FALSE: i32 = 0;
const OPJ_J2K_DEFAULT_NB_SEGS: u32 = 10;
const THRESH_CALC: OpjStubField = 0;
const FINAL_PASS: OpjStubField = 1;
const RATE_DISTORTION_RATIO: OpjStubField = 0;
const FIXED_DISTORTION_RATIO: OpjStubField = 1;
const J2K_CCP_CBLKSTY_PTERM: u32 = 0x10;
const OPJ_PROFILE_CINEMA_2K: u16 = 0x0003;
const OPJ_PROFILE_CINEMA_S4K: u16 = 0x0006;
const OPJ_PROFILE_IMF_2K: u16 = 0x0400;
const OPJ_PROFILE_IMF_8K_R: u16 = 0x0900;

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_pass {
    /// C type: `OPJ_UINT32`
    pub rate: u32,
    /// C type: `OPJ_FLOAT64`
    pub distortiondec: f64,
    /// C type: `OPJ_UINT32`
    pub len: u32,
    /// C type: `OPJ_BITFIELD`
    pub term: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_layer {
    /// C type: `OPJ_UINT32`
    pub numpasses: u32,
    /// C type: `OPJ_UINT32`
    pub len: u32,
    /// C type: `OPJ_FLOAT64`
    pub disto: f64,
    /// C type: `OPJ_BYTE *`
    pub data: *mut u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_cblk_enc {
    /// C type: `OPJ_BYTE *`
    pub data: *mut u8,
    /// C type: `opj_tcd_layer_t *`
    pub layers: *mut opj_tcd_layer,
    /// C type: `opj_tcd_pass_t *`
    pub passes: *mut opj_tcd_pass,
    /// C type: `OPJ_INT32`
    pub x0: i32,
    /// C type: `OPJ_INT32`
    pub y0: i32,
    /// C type: `OPJ_INT32`
    pub x1: i32,
    /// C type: `OPJ_INT32`
    pub y1: i32,
    /// C type: `OPJ_UINT32`
    pub numbps: u32,
    /// C type: `OPJ_UINT32`
    pub numlenbits: u32,
    /// C type: `OPJ_UINT32`
    pub data_size: u32,
    /// C type: `OPJ_UINT32`
    pub numpasses: u32,
    /// C type: `OPJ_UINT32`
    pub numpassesinlayers: u32,
    /// C type: `OPJ_UINT32`
    pub totalpasses: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_seg_data_chunk {
    /// C type: `OPJ_BYTE *`
    pub data: *mut u8,
    /// C type: `OPJ_UINT32`
    pub len: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_seg {
    /// C type: `OPJ_UINT32`
    pub len: u32,
    /// C type: `OPJ_UINT32`
    pub numpasses: u32,
    /// C type: `OPJ_UINT32`
    pub real_num_passes: u32,
    /// C type: `OPJ_UINT32`
    pub maxpasses: u32,
    /// C type: `OPJ_UINT32`
    pub numnewpasses: u32,
    /// C type: `OPJ_UINT32`
    pub newlen: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_cblk_dec {
    /// C type: `opj_tcd_seg_t *`
    pub segs: *mut opj_tcd_seg,
    /// C type: `opj_tcd_seg_data_chunk_t *`
    pub chunks: *mut opj_tcd_seg_data_chunk,
    /// C type: `OPJ_INT32`
    pub x0: i32,
    /// C type: `OPJ_INT32`
    pub y0: i32,
    /// C type: `OPJ_INT32`
    pub x1: i32,
    /// C type: `OPJ_INT32`
    pub y1: i32,
    /// C type: `OPJ_UINT32`
    pub mb: u32,
    /// C type: `OPJ_UINT32`
    pub numbps: u32,
    /// C type: `OPJ_UINT32`
    pub numlenbits: u32,
    /// C type: `OPJ_UINT32`
    pub numnewpasses: u32,
    /// C type: `OPJ_UINT32`
    pub numsegs: u32,
    /// C type: `OPJ_UINT32`
    pub real_num_segs: u32,
    /// C type: `OPJ_UINT32`
    pub m_current_max_segs: u32,
    /// C type: `OPJ_UINT32`
    pub numchunks: u32,
    /// C type: `OPJ_UINT32`
    pub numchunksalloc: u32,
    /// C type: `OPJ_INT32 *`
    pub decoded_data: *mut i32,
    /// C type: `OPJ_BOOL`
    pub corrupted: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_precinct {
    /// C type: `OPJ_INT32`
    pub x0: i32,
    /// C type: `OPJ_INT32`
    pub y0: i32,
    /// C type: `OPJ_INT32`
    pub x1: i32,
    /// C type: `OPJ_INT32`
    pub y1: i32,
    /// C type: `OPJ_UINT32`
    pub cw: u32,
    /// C type: `OPJ_UINT32`
    pub ch: u32,
    /// C type: `union {                         /* code-blocks information */ opj_tcd_cblk_enc_t* enc; opj_tcd_cblk_dec_t* dec; void*               blocks; }`
    pub cblks: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub block_size: u32,
    /// C type: `opj_tgt_tree_t *`
    pub incltree: OpjStubField,
    /// C type: `opj_tgt_tree_t *`
    pub imsbtree: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_band {
    /// C type: `OPJ_INT32`
    pub x0: i32,
    /// C type: `OPJ_INT32`
    pub y0: i32,
    /// C type: `OPJ_INT32`
    pub x1: i32,
    /// C type: `OPJ_INT32`
    pub y1: i32,
    /// C type: `OPJ_UINT32`
    pub bandno: u32,
    /// C type: `opj_tcd_precinct_t *`
    pub precincts: *mut opj_tcd_precinct,
    /// C type: `OPJ_UINT32`
    pub precincts_data_size: u32,
    /// C type: `OPJ_INT32`
    pub numbps: i32,
    /// C type: `OPJ_FLOAT32`
    pub stepsize: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_resolution {
    /// C type: `OPJ_INT32`
    pub x0: i32,
    /// C type: `OPJ_INT32`
    pub y0: i32,
    /// C type: `OPJ_INT32`
    pub x1: i32,
    /// C type: `OPJ_INT32`
    pub y1: i32,
    /// C type: `OPJ_UINT32`
    pub pw: u32,
    /// C type: `OPJ_UINT32`
    pub ph: u32,
    /// C type: `OPJ_UINT32`
    pub numbands: u32,
    /// C type: `opj_tcd_band_t[]`
    pub bands: [opj_tcd_band; 3],
    /// C type: `OPJ_UINT32`
    pub win_x0: u32,
    /// C type: `OPJ_UINT32`
    pub win_y0: u32,
    /// C type: `OPJ_UINT32`
    pub win_x1: u32,
    /// C type: `OPJ_UINT32`
    pub win_y1: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_tilecomp {
    /// C type: `OPJ_INT32`
    pub x0: i32,
    /// C type: `OPJ_INT32`
    pub y0: i32,
    /// C type: `OPJ_INT32`
    pub x1: i32,
    /// C type: `OPJ_INT32`
    pub y1: i32,
    /// C type: `OPJ_UINT32`
    pub compno: u32,
    /// C type: `OPJ_UINT32`
    pub numresolutions: u32,
    /// C type: `OPJ_UINT32`
    pub minimum_num_resolutions: u32,
    /// C type: `opj_tcd_resolution_t *`
    pub resolutions: *mut opj_tcd_resolution,
    /// C type: `OPJ_UINT32`
    pub resolutions_size: u32,
    /// C type: `OPJ_INT32 *`
    pub data: *mut i32,
    /// C type: `OPJ_BOOL`
    pub owns_data: i32,
    /// C type: `size_t`
    pub data_size_needed: usize,
    /// C type: `size_t`
    pub data_size: usize,
    /// C type: `OPJ_INT32 *`
    pub data_win: *mut i32,
    /// C type: `OPJ_UINT32`
    pub win_x0: u32,
    /// C type: `OPJ_UINT32`
    pub win_y0: u32,
    /// C type: `OPJ_UINT32`
    pub win_x1: u32,
    /// C type: `OPJ_UINT32`
    pub win_y1: u32,
    /// C type: `OPJ_SIZE_T`
    pub numpix: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_tcd_tile {
    /// C type: `OPJ_INT32`
    pub x0: i32,
    /// C type: `OPJ_INT32`
    pub y0: i32,
    /// C type: `OPJ_INT32`
    pub x1: i32,
    /// C type: `OPJ_INT32`
    pub y1: i32,
    /// C type: `OPJ_UINT32`
    pub numcomps: u32,
    /// C type: `opj_tcd_tilecomp_t *`
    pub comps: *mut opj_tcd_tilecomp,
    /// C type: `OPJ_SIZE_T`
    pub numpix: usize,
    /// C type: `OPJ_FLOAT64`
    pub distotile: f64,
    /// C type: `OPJ_FLOAT64[]`
    pub distolayer: [f64; 100],
    /// C type: `OPJ_UINT32`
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
            comps: ptr::null_mut(),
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

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd {
    /// C type: `OPJ_INT32`
    pub tp_pos: i32,
    /// C type: `OPJ_UINT32`
    pub tp_num: u32,
    /// C type: `OPJ_UINT32`
    pub cur_tp_num: u32,
    /// C type: `OPJ_UINT32`
    pub cur_totnum_tp: u32,
    /// C type: `OPJ_UINT32`
    pub cur_pino: u32,
    /// C type: `opj_tcd_image_t *`
    pub tcd_image: *mut opj_tcd_image,
    /// C type: `opj_image_t *`
    pub image: *mut openjpeg::opj_image,
    /// C type: `opj_cp_t *`
    pub cp: *mut j2k::opj_cp,
    /// C type: `opj_tcp_t *`
    pub tcp: *mut j2k::opj_tcp,
    /// C type: `OPJ_UINT32`
    pub tcd_tileno: u32,
    /// C type: `OPJ_BITFIELD`
    pub m_is_decoder: u32,
    /// C type: `opj_thread_pool_t *`
    pub thread_pool: OpjStubField,
    /// C type: `OPJ_UINT32`
    pub win_x0: u32,
    /// C type: `OPJ_UINT32`
    pub win_y0: u32,
    /// C type: `OPJ_UINT32`
    pub win_x1: u32,
    /// C type: `OPJ_UINT32`
    pub win_y1: u32,
    /// C type: `OPJ_BOOL`
    pub whole_tile_decoding: i32,
    /// C type: `OPJ_BOOL *`
    pub used_component: *mut i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tcd_marker_info {
    /// C type: `OPJ_BOOL`
    pub need_plt: i32,
    /// C type: `OPJ_UINT32`
    pub packet_count: u32,
    /// C type: `OPJ_UINT32 *`
    pub p_packet_size: *mut u32,
}

/// Original C function: `tcd_dump` (openjpeg/src/lib/openjp2/tcd.c:51).
pub unsafe fn tcd_dump(fd: OpjStubField, tcd: OpjStubField, img: OpjStubField) {
    let _ = (fd, tcd, img);
}

/// Original C function: `opj_tcd_create` (openjpeg/src/lib/openjp2/tcd.c:208).
pub unsafe fn opj_tcd_create(p_is_decoder: i32) -> OpjStubField {
    let l_tcd = opj_malloc::opj_calloc(1, size_of::<opj_tcd>()) as *mut opj_tcd;
    if l_tcd.is_null() {
        return 0;
    }

    (*l_tcd).m_is_decoder = if p_is_decoder != 0 { 1 } else { 0 };

    (*l_tcd).tcd_image =
        opj_malloc::opj_calloc(1, size_of::<opj_tcd_image>()) as *mut opj_tcd_image;
    if (*l_tcd).tcd_image.is_null() {
        opj_malloc::opj_free(l_tcd as OpjStubField);
        return 0;
    }

    l_tcd as OpjStubField
}

/// Original C function: `opj_tcd_rateallocate_fixed` (openjpeg/src/lib/openjp2/tcd.c:232).
pub unsafe fn opj_tcd_rateallocate_fixed(tcd: OpjStubField) {
    let tcd = tcd as *mut opj_tcd;
    let mut layno = 0;
    while layno < (*(*tcd).tcp).numlayers {
        opj_tcd_makelayer_fixed(tcd as OpjStubField, layno, 1);
        layno += 1;
    }
}

/// Original C function: `opj_tcd_makelayer` (openjpeg/src/lib/openjp2/tcd.c:247).
pub unsafe fn opj_tcd_makelayer(tcd: OpjStubField, layno: u32, thresh: f64, final_: u32) -> i32 {
    let tcd = tcd as *mut opj_tcd;
    let tcd_tile = (*(*tcd).tcd_image).tiles;
    let mut layer_allocation_is_same = OPJ_TRUE;

    (*tcd_tile).distolayer[layno as usize] = 0.0;

    let mut compno = 0;
    while compno < (*tcd_tile).numcomps {
        let tilec = (*tcd_tile).comps.add(compno as usize);
        let mut resno = 0;
        while resno < (*tilec).numresolutions {
            let res = (*tilec).resolutions.add(resno as usize);
            let mut bandno = 0;
            while bandno < (*res).numbands {
                let band = (*res).bands.as_mut_ptr().add(bandno as usize);
                if opj_tcd_is_band_empty(band as OpjStubField) != 0 {
                    bandno += 1;
                    continue;
                }

                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let prc = (*band).precincts.add(precno as usize);
                    let mut cblkno = 0;
                    while cblkno < (*prc).cw * (*prc).ch {
                        let cblk = ((*prc).cblks as *mut opj_tcd_cblk_enc).add(cblkno as usize);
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
                            layer_allocation_is_same = OPJ_FALSE;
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

                        if final_ != 0 {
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
pub unsafe fn opj_tcd_makelayer_fixed(tcd: OpjStubField, layno: u32, final_: u32) {
    let tcd = tcd as *mut opj_tcd;
    let tcd_tile = (*(*tcd).tcd_image).tiles;
    let tcd_tcp = (*tcd).tcp;
    let cp = (*tcd).cp;
    let matrice_ptr = (*cp).m_specific_param.m_enc.m_matrice as *const i32;

    let mut compno = 0;
    while compno < (*tcd_tile).numcomps {
        let tilec = (*tcd_tile).comps.add(compno as usize);
        let img_comp =
            ((*(*tcd).image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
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
                if opj_tcd_is_band_empty(band as OpjStubField) != 0 {
                    bandno += 1;
                    continue;
                }
                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let prc = (*band).precincts.add(precno as usize);
                    let mut cblkno = 0;
                    while cblkno < (*prc).cw * (*prc).ch {
                        let cblk = ((*prc).cblks as *mut opj_tcd_cblk_enc).add(cblkno as usize);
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

                        if final_ != 0 {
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
    tcd: OpjStubField,
    dest: *mut u8,
    p_data_written: *mut u32,
    len: u32,
    cstr_info: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let tcd = tcd as *mut opj_tcd;
    let cstr_info = cstr_info as *mut openjpeg::opj_codestream_info;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let cp = (*tcd).cp;
    let tcd_tile = (*(*tcd).tcd_image).tiles;
    let tcd_tcp = (*tcd).tcp;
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
        let tilec = (*tcd_tile).comps.add(compno as usize);
        let img_comp =
            ((*(*tcd).image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
        (*tilec).numpix = 0;

        let mut resno = 0;
        while resno < (*tilec).numresolutions {
            let res = (*tilec).resolutions.add(resno as usize);
            let mut bandno = 0;
            while bandno < (*res).numbands {
                let band = (*res).bands.as_mut_ptr().add(bandno as usize);
                if opj_tcd_is_band_empty(band as OpjStubField) != 0 {
                    bandno += 1;
                    continue;
                }

                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let prc = (*band).precincts.add(precno as usize);
                    let mut cblkno = 0;
                    while cblkno < (*prc).cw * (*prc).ch {
                        let cblk = ((*prc).cblks as *mut opj_tcd_cblk_enc).add(cblkno as usize);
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

    if !cstr_info.is_null() {
        let tile_info =
            ((*cstr_info).tile as *mut openjpeg::opj_tile_info).add((*tcd).tcd_tileno as usize);
        (*tile_info).numpix = (*tcd_tile).numpix as i32;
        (*tile_info).distotile = (*tcd_tile).distotile;
        (*tile_info).thresh =
            opj_malloc::opj_malloc((*tcd_tcp).numlayers as usize * size_of::<f64>())
                as *mut core::ffi::c_void;
        if (*tile_info).thresh.is_null() {
            return OPJ_FALSE;
        }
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

        if (((*l_enc).m_quality_layer_alloc_strategy == RATE_DISTORTION_RATIO)
            && (*rates.add(layno as usize) > 0.0))
            || (((*l_enc).m_quality_layer_alloc_strategy == FIXED_DISTORTION_RATIO)
                && (*distoratio.add(layno as usize) > 0.0))
        {
            let t2 = t2::opj_t2_create((*tcd).image, cp);
            let mut thresh = 0.0f64;
            let mut last_layer_allocation_ok = OPJ_FALSE;
            if t2.is_null() {
                return OPJ_FALSE;
            }

            let mut i = 0;
            while i < 128 {
                let distoachieved;
                let new_thresh = (lo + hi) / 2.0;
                if (new_thresh - thresh).abs() <= 0.5 * 1e-5 * thresh {
                    break;
                }
                thresh = new_thresh;

                let layer_allocation_is_same =
                    opj_tcd_makelayer(tcd as OpjStubField, layno, thresh, 0) != 0 && i != 0;
                if (*l_enc).m_quality_layer_alloc_strategy == FIXED_DISTORTION_RATIO {
                    if (u32::from((*cp).rsiz) >= u32::from(OPJ_PROFILE_CINEMA_2K)
                        && u32::from((*cp).rsiz) <= u32::from(OPJ_PROFILE_CINEMA_S4K))
                        || (u32::from((*cp).rsiz) >= u32::from(OPJ_PROFILE_IMF_2K)
                            && u32::from((*cp).rsiz) <= (u32::from(OPJ_PROFILE_IMF_8K_R) | 0x009b))
                    {
                        if t2::opj_t2_encode_packets(
                            t2,
                            (*tcd).tcd_tileno,
                            tcd_tile,
                            layno + 1,
                            dest,
                            p_data_written,
                            maxlen,
                            cstr_info,
                            ptr::null_mut(),
                            (*tcd).cur_tp_num,
                            (*tcd).tp_pos,
                            (*tcd).cur_pino,
                            THRESH_CALC,
                            p_manager,
                        ) == 0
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
                } else if (layer_allocation_is_same && last_layer_allocation_ok == 0)
                    || (!layer_allocation_is_same
                        && t2::opj_t2_encode_packets(
                            t2,
                            (*tcd).tcd_tileno,
                            tcd_tile,
                            layno + 1,
                            dest,
                            p_data_written,
                            maxlen,
                            cstr_info,
                            ptr::null_mut(),
                            (*tcd).cur_tp_num,
                            (*tcd).tp_pos,
                            (*tcd).cur_pino,
                            THRESH_CALC,
                            p_manager,
                        ) == 0)
                {
                    last_layer_allocation_ok = OPJ_FALSE;
                    lo = thresh;
                    i += 1;
                    continue;
                } else {
                    last_layer_allocation_ok = OPJ_TRUE;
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
            t2::opj_t2_destroy(t2);
        } else {
            goodthresh = -1.0;
        }

        if !cstr_info.is_null() {
            let tile_info =
                ((*cstr_info).tile as *mut openjpeg::opj_tile_info).add((*tcd).tcd_tileno as usize);
            *((*tile_info).thresh as *mut f64).add(layno as usize) = goodthresh;
        }

        opj_tcd_makelayer(tcd as OpjStubField, layno, goodthresh, 1);
        cumdisto[layno as usize] = if layno == 0 {
            (*tcd_tile).distolayer[0]
        } else {
            cumdisto[(layno - 1) as usize] + (*tcd_tile).distolayer[layno as usize]
        };
        layno += 1;
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_init` (openjpeg/src/lib/openjp2/tcd.c:714).
pub unsafe fn opj_tcd_init(
    p_tcd: OpjStubField,
    p_image: OpjStubField,
    p_cp: OpjStubField,
    p_tp: OpjStubField,
) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let p_image = p_image as *mut openjpeg::opj_image;
    let p_cp = p_cp as *mut j2k::opj_cp;
    (*p_tcd).image = p_image;
    (*p_tcd).cp = p_cp;

    (*(*p_tcd).tcd_image).tiles =
        opj_malloc::opj_calloc(1, size_of::<opj_tcd_tile>()) as *mut opj_tcd_tile;
    if (*(*p_tcd).tcd_image).tiles.is_null() {
        return OPJ_FALSE;
    }

    (*(*(*p_tcd).tcd_image).tiles).comps =
        opj_malloc::opj_calloc((*p_image).numcomps as usize, size_of::<opj_tcd_tilecomp>())
            as *mut opj_tcd_tilecomp;
    if (*(*(*p_tcd).tcd_image).tiles).comps.is_null() {
        return OPJ_FALSE;
    }

    (*(*(*p_tcd).tcd_image).tiles).numcomps = (*p_image).numcomps;
    (*p_tcd).tp_pos = 0;
    (*p_tcd).thread_pool = p_tp;

    OPJ_TRUE
}

/// Original C function: `opj_tcd_destroy` (openjpeg/src/lib/openjp2/tcd.c:744).
pub unsafe fn opj_tcd_destroy(tcd: OpjStubField) {
    let tcd = tcd as *mut opj_tcd;
    if !tcd.is_null() {
        opj_tcd_free_tile(tcd as OpjStubField);

        if !(*tcd).tcd_image.is_null() {
            opj_malloc::opj_free((*tcd).tcd_image as OpjStubField);
            (*tcd).tcd_image = ptr::null_mut();
        }

        opj_malloc::opj_free((*tcd).used_component as OpjStubField);
        opj_malloc::opj_free(tcd as OpjStubField);
    }
}

/// Original C function: `opj_alloc_tile_component_data` (openjpeg/src/lib/openjp2/tcd.c:760).
pub unsafe fn opj_alloc_tile_component_data(l_tilec: OpjStubField) -> i32 {
    let l_tilec = l_tilec as *mut opj_tcd_tilecomp;
    if (*l_tilec).data.is_null()
        || (((*l_tilec).data_size_needed > (*l_tilec).data_size)
            && ((*l_tilec).owns_data == OPJ_FALSE))
    {
        (*l_tilec).data = opj_malloc::opj_aligned_malloc((*l_tilec).data_size_needed) as *mut i32;
        if (*l_tilec).data.is_null() && (*l_tilec).data_size_needed != 0 {
            return OPJ_FALSE;
        }
        (*l_tilec).data_size = (*l_tilec).data_size_needed;
        (*l_tilec).owns_data = OPJ_TRUE;
    } else if (*l_tilec).data_size_needed > (*l_tilec).data_size {
        opj_malloc::opj_aligned_free((*l_tilec).data as OpjStubField);
        (*l_tilec).data = opj_malloc::opj_aligned_malloc((*l_tilec).data_size_needed) as *mut i32;
        if (*l_tilec).data.is_null() {
            (*l_tilec).data_size = 0;
            (*l_tilec).data_size_needed = 0;
            (*l_tilec).owns_data = OPJ_FALSE;
            return OPJ_FALSE;
        }
        (*l_tilec).data_size = (*l_tilec).data_size_needed;
        (*l_tilec).owns_data = OPJ_TRUE;
    }
    OPJ_TRUE
}

/// Original C function: `opj_tcd_init_tile` (openjpeg/src/lib/openjp2/tcd.c:791).
pub unsafe fn opj_tcd_init_tile(
    p_tcd: OpjStubField,
    p_tile_no: u32,
    is_encoder: i32,
    sizeof_block: usize,
    manager: OpjStubField,
) -> OpjStubField {
    let p_tcd = p_tcd as *mut opj_tcd;
    let l_cp = (*p_tcd).cp;
    let l_tcp = ((*l_cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tccp = (*l_tcp).tccps as *mut j2k::opj_tccp;
    let mut l_tilec = (*l_tile).comps;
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
            manager as *mut event::opj_event_mgr,
            event::EVT_ERROR,
            c"Tile X coordinates are not supported\n".as_ptr(),
        );
        return OPJ_FALSE as OpjStubField;
    }

    let l_ty0 = (*l_cp).ty0 + q * (*l_cp).tdy;
    (*l_tile).y0 = opj_intmath::opj_uint_max(l_ty0, (*l_image).y0) as i32;
    (*l_tile).y1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_ty0, (*l_cp).tdy),
        (*l_image).y1,
    ) as i32;
    if (*l_tile).y0 < 0 || (*l_tile).y1 <= (*l_tile).y0 {
        event::opj_event_msg(
            manager as *mut event::opj_event_mgr,
            event::EVT_ERROR,
            c"Tile Y coordinates are not supported\n".as_ptr(),
        );
        return OPJ_FALSE as OpjStubField;
    }

    if (*l_tccp).numresolutions == 0 {
        event::opj_event_msg(
            manager as *mut event::opj_event_mgr,
            event::EVT_ERROR,
            c"tiles require at least one resolution\n".as_ptr(),
        );
        return OPJ_FALSE as OpjStubField;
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

        if is_encoder != 0 {
            let w = ((*l_tilec).x1 - (*l_tilec).x0) as usize;
            let h = ((*l_tilec).y1 - (*l_tilec).y0) as usize;
            if h > 0 && w > usize::MAX / h {
                event::opj_event_msg(
                    manager as *mut event::opj_event_mgr,
                    event::EVT_ERROR,
                    c"Size of tile data exceeds system limits\n".as_ptr(),
                );
                return OPJ_FALSE as OpjStubField;
            }
            let mut l_tile_data_size = w * h;
            if usize::MAX / size_of::<u32>() < l_tile_data_size {
                event::opj_event_msg(
                    manager as *mut event::opj_event_mgr,
                    event::EVT_ERROR,
                    c"Size of tile data exceeds system limits\n".as_ptr(),
                );
                return OPJ_FALSE as OpjStubField;
            }
            l_tile_data_size *= size_of::<u32>();
            (*l_tilec).data_size_needed = l_tile_data_size;
        }

        let l_data_size = (*l_tilec).numresolutions * size_of::<opj_tcd_resolution>() as u32;

        openjpeg::opj_image_data_free((*l_tilec).data_win as *mut core::ffi::c_void);
        (*l_tilec).data_win = ptr::null_mut();
        (*l_tilec).win_x0 = 0;
        (*l_tilec).win_y0 = 0;
        (*l_tilec).win_x1 = 0;
        (*l_tilec).win_y1 = 0;

        if (*l_tilec).resolutions.is_null() {
            (*l_tilec).resolutions =
                opj_malloc::opj_malloc(l_data_size as usize) as *mut opj_tcd_resolution;
            if (*l_tilec).resolutions.is_null() {
                return OPJ_FALSE as OpjStubField;
            }
            (*l_tilec).resolutions_size = l_data_size;
            ptr::write_bytes((*l_tilec).resolutions as *mut u8, 0, l_data_size as usize);
        } else if l_data_size > (*l_tilec).resolutions_size {
            let new_resolutions = opj_malloc::opj_realloc(
                (*l_tilec).resolutions as OpjStubField,
                l_data_size as usize,
            ) as *mut opj_tcd_resolution;
            if new_resolutions.is_null() {
                event::opj_event_msg(
                    manager as *mut event::opj_event_mgr,
                    event::EVT_ERROR,
                    c"Not enough memory for tile resolutions\n".as_ptr(),
                );
                opj_malloc::opj_free((*l_tilec).resolutions as OpjStubField);
                (*l_tilec).resolutions = ptr::null_mut();
                (*l_tilec).resolutions_size = 0;
                return OPJ_FALSE as OpjStubField;
            }
            let old_size = (*l_tilec).resolutions_size;
            (*l_tilec).resolutions = new_resolutions;
            ptr::write_bytes(
                ((*l_tilec).resolutions as *mut u8).add(old_size as usize),
                0,
                (l_data_size - old_size) as usize,
            );
            (*l_tilec).resolutions_size = l_data_size;
        }

        let mut l_level_no = (*l_tilec).numresolutions;
        let mut l_res = (*l_tilec).resolutions;
        let mut l_step_size = (*l_tccp).stepsizes as *mut j2k::opj_stepsize;

        let mut resno = 0;
        while resno < (*l_tilec).numresolutions {
            let mut l_x0b;
            let mut l_y0b;
            l_level_no -= 1;
            (*l_res).x0 = opj_intmath::opj_int_ceildivpow2((*l_tilec).x0, l_level_no as i32);
            (*l_res).y0 = opj_intmath::opj_int_ceildivpow2((*l_tilec).y0, l_level_no as i32);
            (*l_res).x1 = opj_intmath::opj_int_ceildivpow2((*l_tilec).x1, l_level_no as i32);
            (*l_res).y1 = opj_intmath::opj_int_ceildivpow2((*l_tilec).y1, l_level_no as i32);

            let l_pdx = *((*l_tccp).prcw as *mut u32).add(resno as usize);
            let l_pdy = *((*l_tccp).prch as *mut u32).add(resno as usize);
            let l_tl_prc_x_start =
                opj_intmath::opj_int_floordivpow2((*l_res).x0, l_pdx as i32) << l_pdx;
            let l_tl_prc_y_start =
                opj_intmath::opj_int_floordivpow2((*l_res).y0, l_pdy as i32) << l_pdy;
            let tmp_x =
                (opj_intmath::opj_int_ceildivpow2((*l_res).x1, l_pdx as i32) as u32) << l_pdx;
            if tmp_x > i32::MAX as u32 {
                event::opj_event_msg(
                    manager as *mut event::opj_event_mgr,
                    event::EVT_ERROR,
                    c"Integer overflow\n".as_ptr(),
                );
                return OPJ_FALSE as OpjStubField;
            }
            let l_br_prc_x_end = tmp_x as i32;
            let tmp_y =
                (opj_intmath::opj_int_ceildivpow2((*l_res).y1, l_pdy as i32) as u32) << l_pdy;
            if tmp_y > i32::MAX as u32 {
                event::opj_event_msg(
                    manager as *mut event::opj_event_mgr,
                    event::EVT_ERROR,
                    c"Integer overflow\n".as_ptr(),
                );
                return OPJ_FALSE as OpjStubField;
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
                    manager as *mut event::opj_event_mgr,
                    event::EVT_ERROR,
                    c"Size of tile data exceeds system limits\n".as_ptr(),
                );
                return OPJ_FALSE as OpjStubField;
            }
            let l_nb_precincts = (*l_res).pw * (*l_res).ph;
            if u32::MAX / (size_of::<opj_tcd_precinct>() as u32) < l_nb_precincts {
                event::opj_event_msg(
                    manager as *mut event::opj_event_mgr,
                    event::EVT_ERROR,
                    c"Size of tile data exceeds system limits\n".as_ptr(),
                );
                return OPJ_FALSE as OpjStubField;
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

                if is_encoder != 0 && opj_tcd_is_band_empty(l_band as OpjStubField) != 0 {
                    l_band = l_band.add(1);
                    l_step_size = l_step_size.add(1);
                    bandno += 1;
                    continue;
                }

                let log2_gain = if is_encoder == 0 && (*l_tccp).qmfbid == 0 {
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

                if (*l_band).precincts.is_null() && l_nb_precincts > 0 {
                    (*l_band).precincts = opj_malloc::opj_malloc(l_nb_precinct_size as usize)
                        as *mut opj_tcd_precinct;
                    if (*l_band).precincts.is_null() {
                        event::opj_event_msg(
                            manager as *mut event::opj_event_mgr,
                            event::EVT_ERROR,
                            c"Not enough memory to handle band precints\n".as_ptr(),
                        );
                        return OPJ_FALSE as OpjStubField;
                    }
                    ptr::write_bytes(
                        (*l_band).precincts as *mut u8,
                        0,
                        l_nb_precinct_size as usize,
                    );
                    (*l_band).precincts_data_size = l_nb_precinct_size;
                } else if (*l_band).precincts_data_size < l_nb_precinct_size {
                    let new_precincts = opj_malloc::opj_realloc(
                        (*l_band).precincts as OpjStubField,
                        l_nb_precinct_size as usize,
                    ) as *mut opj_tcd_precinct;
                    if new_precincts.is_null() {
                        event::opj_event_msg(
                            manager as *mut event::opj_event_mgr,
                            event::EVT_ERROR,
                            c"Not enough memory to handle band precints\n".as_ptr(),
                        );
                        opj_malloc::opj_free((*l_band).precincts as OpjStubField);
                        (*l_band).precincts = ptr::null_mut();
                        (*l_band).precincts_data_size = 0;
                        return OPJ_FALSE as OpjStubField;
                    }
                    let old_size = (*l_band).precincts_data_size;
                    (*l_band).precincts = new_precincts;
                    ptr::write_bytes(
                        ((*l_band).precincts as *mut u8).add(old_size as usize),
                        0,
                        (l_nb_precinct_size - old_size) as usize,
                    );
                    (*l_band).precincts_data_size = l_nb_precinct_size;
                }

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
                            manager as *mut event::opj_event_mgr,
                            event::EVT_ERROR,
                            c"Size of code block data exceeds system limits\n".as_ptr(),
                        );
                        return OPJ_FALSE as OpjStubField;
                    }
                    let l_nb_code_blocks_size = l_nb_code_blocks * sizeof_block as u32;

                    if (*l_current_precinct).cblks.is_null() && l_nb_code_blocks > 0 {
                        (*l_current_precinct).cblks =
                            opj_malloc::opj_malloc(l_nb_code_blocks_size as usize)
                                as *mut core::ffi::c_void;
                        if (*l_current_precinct).cblks.is_null() {
                            return OPJ_FALSE as OpjStubField;
                        }
                        ptr::write_bytes(
                            (*l_current_precinct).cblks as *mut u8,
                            0,
                            l_nb_code_blocks_size as usize,
                        );
                        (*l_current_precinct).block_size = l_nb_code_blocks_size;
                    } else if l_nb_code_blocks_size > (*l_current_precinct).block_size {
                        let new_blocks = opj_malloc::opj_realloc(
                            (*l_current_precinct).cblks as OpjStubField,
                            l_nb_code_blocks_size as usize,
                        ) as *mut core::ffi::c_void;
                        if new_blocks.is_null() {
                            opj_malloc::opj_free((*l_current_precinct).cblks as OpjStubField);
                            (*l_current_precinct).cblks = ptr::null_mut();
                            (*l_current_precinct).block_size = 0;
                            event::opj_event_msg(
                                manager as *mut event::opj_event_mgr,
                                event::EVT_ERROR,
                                c"Not enough memory for current precinct codeblock element\n"
                                    .as_ptr(),
                            );
                            return OPJ_FALSE as OpjStubField;
                        }
                        let old_size = (*l_current_precinct).block_size;
                        (*l_current_precinct).cblks = new_blocks;
                        ptr::write_bytes(
                            ((*l_current_precinct).cblks as *mut u8).add(old_size as usize),
                            0,
                            (l_nb_code_blocks_size - old_size) as usize,
                        );
                        (*l_current_precinct).block_size = l_nb_code_blocks_size;
                    }

                    if (*l_current_precinct).incltree == 0 {
                        (*l_current_precinct).incltree = tgt::opj_tgt_create(
                            (*l_current_precinct).cw,
                            (*l_current_precinct).ch,
                            manager,
                        );
                    } else {
                        (*l_current_precinct).incltree = tgt::opj_tgt_init(
                            (*l_current_precinct).incltree,
                            (*l_current_precinct).cw,
                            (*l_current_precinct).ch,
                            manager,
                        );
                    }

                    if (*l_current_precinct).imsbtree == 0 {
                        (*l_current_precinct).imsbtree = tgt::opj_tgt_create(
                            (*l_current_precinct).cw,
                            (*l_current_precinct).ch,
                            manager,
                        );
                    } else {
                        (*l_current_precinct).imsbtree = tgt::opj_tgt_init(
                            (*l_current_precinct).imsbtree,
                            (*l_current_precinct).cw,
                            (*l_current_precinct).ch,
                            manager,
                        );
                    }

                    let mut cblkno = 0;
                    while cblkno < l_nb_code_blocks {
                        let cblkxstart = tlcblkxstart
                            + (cblkno % (*l_current_precinct).cw) as i32 * (1 << cblkwidthexpn);
                        let cblkystart = tlcblkystart
                            + (cblkno / (*l_current_precinct).cw) as i32 * (1 << cblkheightexpn);
                        let cblkxend = cblkxstart + (1 << cblkwidthexpn);
                        let cblkyend = cblkystart + (1 << cblkheightexpn);

                        if is_encoder != 0 {
                            let l_code_block = ((*l_current_precinct).cblks
                                as *mut opj_tcd_cblk_enc)
                                .add(cblkno as usize);
                            if opj_tcd_code_block_enc_allocate(l_code_block as OpjStubField) == 0 {
                                return OPJ_FALSE as OpjStubField;
                            }
                            (*l_code_block).x0 =
                                opj_intmath::opj_int_max(cblkxstart, (*l_current_precinct).x0);
                            (*l_code_block).y0 =
                                opj_intmath::opj_int_max(cblkystart, (*l_current_precinct).y0);
                            (*l_code_block).x1 =
                                opj_intmath::opj_int_min(cblkxend, (*l_current_precinct).x1);
                            (*l_code_block).y1 =
                                opj_intmath::opj_int_min(cblkyend, (*l_current_precinct).y1);
                            if opj_tcd_code_block_enc_allocate_data(l_code_block as OpjStubField)
                                == 0
                            {
                                return OPJ_FALSE as OpjStubField;
                            }
                        } else {
                            let l_code_block = ((*l_current_precinct).cblks
                                as *mut opj_tcd_cblk_dec)
                                .add(cblkno as usize);
                            if opj_tcd_code_block_dec_allocate(l_code_block as OpjStubField) == 0 {
                                return OPJ_FALSE as OpjStubField;
                            }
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

    OPJ_TRUE as OpjStubField
}

/// Original C function: `opj_tcd_init_encode_tile` (openjpeg/src/lib/openjp2/tcd.c:1266).
pub unsafe fn opj_tcd_init_encode_tile(
    p_tcd: OpjStubField,
    p_tile_no: u32,
    p_manager: OpjStubField,
) -> i32 {
    opj_tcd_init_tile(
        p_tcd,
        p_tile_no,
        OPJ_TRUE,
        size_of::<opj_tcd_cblk_enc>(),
        p_manager,
    ) as i32
}

/// Original C function: `opj_tcd_init_decode_tile` (openjpeg/src/lib/openjp2/tcd.c:1273).
pub unsafe fn opj_tcd_init_decode_tile(
    p_tcd: OpjStubField,
    p_tile_no: u32,
    p_manager: OpjStubField,
) -> i32 {
    opj_tcd_init_tile(
        p_tcd,
        p_tile_no,
        OPJ_FALSE,
        size_of::<opj_tcd_cblk_dec>(),
        p_manager,
    ) as i32
}

/// Original C function: `opj_tcd_code_block_enc_allocate` (openjpeg/src/lib/openjp2/tcd.c:1283).
pub unsafe fn opj_tcd_code_block_enc_allocate(p_code_block: OpjStubField) -> i32 {
    let p_code_block = p_code_block as *mut opj_tcd_cblk_enc;
    if (*p_code_block).layers.is_null() {
        (*p_code_block).layers =
            opj_malloc::opj_calloc(100, size_of::<opj_tcd_layer>()) as *mut opj_tcd_layer;
        if (*p_code_block).layers.is_null() {
            return OPJ_FALSE;
        }
    }
    if (*p_code_block).passes.is_null() {
        (*p_code_block).passes =
            opj_malloc::opj_calloc(100, size_of::<opj_tcd_pass>()) as *mut opj_tcd_pass;
        if (*p_code_block).passes.is_null() {
            return OPJ_FALSE;
        }
    }
    OPJ_TRUE
}

/// Original C function: `opj_tcd_code_block_enc_allocate_data` (openjpeg/src/lib/openjp2/tcd.c:1307).
pub unsafe fn opj_tcd_code_block_enc_allocate_data(p_code_block: OpjStubField) -> i32 {
    let p_code_block = p_code_block as *mut opj_tcd_cblk_enc;
    let l_data_size = 74u32
        + (((*p_code_block).x1 - (*p_code_block).x0)
            * ((*p_code_block).y1 - (*p_code_block).y0)
            * size_of::<u32>() as i32) as u32;

    if l_data_size > (*p_code_block).data_size {
        if !(*p_code_block).data.is_null() {
            opj_malloc::opj_free((*p_code_block).data.sub(1) as OpjStubField);
        }
        (*p_code_block).data = opj_malloc::opj_malloc((l_data_size + 1) as usize) as *mut u8;
        if (*p_code_block).data.is_null() {
            (*p_code_block).data_size = 0;
            return OPJ_FALSE;
        }
        (*p_code_block).data_size = l_data_size;
        *(*p_code_block).data = 0;
        (*p_code_block).data = (*p_code_block).data.add(1);
    }
    OPJ_TRUE
}

/// Original C function: `opj_tcd_reinit_segment` (openjpeg/src/lib/openjp2/tcd.c:1348).
pub unsafe fn opj_tcd_reinit_segment(seg: OpjStubField) {
    let seg = seg as *mut opj_tcd_seg;
    ptr::write_bytes(seg, 0, 1);
}

/// Original C function: `opj_tcd_code_block_dec_allocate` (openjpeg/src/lib/openjp2/tcd.c:1356).
pub unsafe fn opj_tcd_code_block_dec_allocate(p_code_block: OpjStubField) -> i32 {
    let p_code_block = p_code_block as *mut opj_tcd_cblk_dec;
    if (*p_code_block).segs.is_null() {
        (*p_code_block).segs =
            opj_malloc::opj_calloc(OPJ_J2K_DEFAULT_NB_SEGS as usize, size_of::<opj_tcd_seg>())
                as *mut opj_tcd_seg;
        if (*p_code_block).segs.is_null() {
            return OPJ_FALSE;
        }
        (*p_code_block).m_current_max_segs = OPJ_J2K_DEFAULT_NB_SEGS;
    } else {
        let l_segs = (*p_code_block).segs;
        let l_current_max_segs = (*p_code_block).m_current_max_segs;
        let l_chunks = (*p_code_block).chunks;
        let l_numchunksalloc = (*p_code_block).numchunksalloc;

        opj_malloc::opj_aligned_free((*p_code_block).decoded_data as OpjStubField);
        (*p_code_block).decoded_data = ptr::null_mut();

        ptr::write_bytes(p_code_block, 0, 1);
        (*p_code_block).segs = l_segs;
        (*p_code_block).m_current_max_segs = l_current_max_segs;
        let mut i = 0;
        while i < l_current_max_segs {
            opj_tcd_reinit_segment(l_segs.add(i as usize) as OpjStubField);
            i += 1;
        }
        (*p_code_block).chunks = l_chunks;
        (*p_code_block).numchunksalloc = l_numchunksalloc;
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_get_decoded_tile_size` (openjpeg/src/lib/openjp2/tcd.c:1394).
pub unsafe fn opj_tcd_get_decoded_tile_size(
    p_tcd: OpjStubField,
    take_into_account_partial_decoding: i32,
) -> u32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let mut l_data_size = 0u32;
    let mut l_tile_comp = (*(*(*p_tcd).tcd_image).tiles).comps;
    let mut l_img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;

    let mut i = 0;
    while i < (*(*p_tcd).image).numcomps {
        let mut l_size_comp = (*l_img_comp).prec >> 3;
        let l_remaining = (*l_img_comp).prec & 7;

        if l_remaining != 0 {
            l_size_comp += 1;
        }

        if l_size_comp == 3 {
            l_size_comp = 4;
        }

        let l_res = (*l_tile_comp)
            .resolutions
            .add(((*l_tile_comp).minimum_num_resolutions - 1) as usize);
        let (w, h) = if take_into_account_partial_decoding != 0
            && (*p_tcd).whole_tile_decoding == OPJ_FALSE
        {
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

        if h > 0 && u32::MAX / w < h {
            return u32::MAX;
        }
        let mut l_temp = w * h;
        if l_size_comp != 0 && u32::MAX / l_size_comp < l_temp {
            return u32::MAX;
        }
        l_temp *= l_size_comp;

        if l_temp > u32::MAX - l_data_size {
            return u32::MAX;
        }
        l_data_size += l_temp;
        l_img_comp = l_img_comp.add(1);
        l_tile_comp = l_tile_comp.add(1);
        i += 1;
    }

    l_data_size
}

/// Original C function: `opj_tcd_encode_tile` (openjpeg/src/lib/openjp2/tcd.c:1449).
pub unsafe fn opj_tcd_encode_tile(
    p_tcd: OpjStubField,
    p_tile_no: u32,
    p_dest: *mut u8,
    p_data_written: *mut u32,
    p_max_length: u32,
    p_cstr_info: OpjStubField,
    p_marker_info: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let p_cstr_info = p_cstr_info as *mut openjpeg::opj_codestream_info;
    let p_marker_info = p_marker_info as *mut opj_tcd_marker_info;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    if (*p_tcd).cur_tp_num == 0 {
        (*p_tcd).tcd_tileno = p_tile_no;
        (*p_tcd).tcp = ((*(*p_tcd).cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);

        if opj_tcd_dc_level_shift_encode(p_tcd as OpjStubField) == 0 {
            return OPJ_FALSE;
        }
        if opj_tcd_mct_encode(p_tcd as OpjStubField) == 0 {
            return OPJ_FALSE;
        }
        if opj_tcd_dwt_encode(p_tcd as OpjStubField) == 0 {
            return OPJ_FALSE;
        }
        if opj_tcd_t1_encode(p_tcd as OpjStubField) == 0 {
            return OPJ_FALSE;
        }
        if opj_tcd_rate_allocate_encode(
            p_tcd as OpjStubField,
            p_dest,
            p_max_length,
            p_cstr_info as OpjStubField,
            p_manager as OpjStubField,
        ) == 0
        {
            return OPJ_FALSE;
        }
    }

    if !p_cstr_info.is_null() {
        (*p_cstr_info).index_write = 1;
    }

    if opj_tcd_t2_encode(
        p_tcd as OpjStubField,
        p_dest,
        p_data_written,
        p_max_length,
        p_cstr_info as OpjStubField,
        p_marker_info as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        return OPJ_FALSE;
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_decode_tile` (openjpeg/src/lib/openjp2/tcd.c:1545).
pub unsafe fn opj_tcd_decode_tile(
    p_tcd: OpjStubField,
    win_x0: u32,
    win_y0: u32,
    win_x1: u32,
    win_y1: u32,
    numcomps_to_decode: u32,
    comps_indices: OpjStubField,
    p_src: OpjStubField,
    p_max_length: u32,
    p_tile_no: u32,
    p_cstr_index: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let comps_indices = comps_indices as *const u32;
    let p_src = p_src as *mut u8;
    let p_cstr_index = p_cstr_index as *mut openjpeg::opj_codestream_info_v2;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_data_read = 0u32;

    (*p_tcd).tcd_tileno = p_tile_no;
    (*p_tcd).tcp = ((*(*p_tcd).cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    (*p_tcd).win_x0 = win_x0;
    (*p_tcd).win_y0 = win_y0;
    (*p_tcd).win_x1 = win_x1;
    (*p_tcd).win_y1 = win_y1;
    (*p_tcd).whole_tile_decoding = OPJ_TRUE;

    opj_malloc::opj_free((*p_tcd).used_component as OpjStubField);
    (*p_tcd).used_component = ptr::null_mut();

    if numcomps_to_decode != 0 {
        let used_component =
            opj_malloc::opj_calloc((*(*p_tcd).image).numcomps as usize, size_of::<i32>())
                as *mut i32;
        if used_component.is_null() {
            return OPJ_FALSE;
        }
        let mut compno = 0;
        while compno < numcomps_to_decode {
            *used_component.add(*comps_indices.add(compno as usize) as usize) = OPJ_TRUE;
            compno += 1;
        }
        (*p_tcd).used_component = used_component;
    }

    let mut compno = 0;
    while compno < (*(*p_tcd).image).numcomps {
        if !(*p_tcd).used_component.is_null() && *(*p_tcd).used_component.add(compno as usize) == 0
        {
            compno += 1;
            continue;
        }
        if opj_tcd_is_whole_tilecomp_decoding(p_tcd as OpjStubField, compno) == 0 {
            (*p_tcd).whole_tile_decoding = OPJ_FALSE;
            break;
        }
        compno += 1;
    }

    if (*p_tcd).whole_tile_decoding != 0 {
        compno = 0;
        while compno < (*(*p_tcd).image).numcomps {
            let tilec = (*(*(*p_tcd).tcd_image).tiles).comps.add(compno as usize);
            let l_res = (*tilec)
                .resolutions
                .add(((*tilec).minimum_num_resolutions - 1) as usize);
            if !(*p_tcd).used_component.is_null()
                && *(*p_tcd).used_component.add(compno as usize) == 0
            {
                compno += 1;
                continue;
            }
            let res_w = ((*l_res).x1 - (*l_res).x0) as usize;
            let res_h = ((*l_res).y1 - (*l_res).y0) as usize;
            if res_h > 0 && res_w > usize::MAX / res_h {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Size of tile data exceeds system limits\n".as_ptr(),
                );
                return OPJ_FALSE;
            }
            let mut l_data_size = res_w * res_h;
            if l_data_size > usize::MAX / size_of::<u32>() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Size of tile data exceeds system limits\n".as_ptr(),
                );
                return OPJ_FALSE;
            }
            l_data_size *= size_of::<u32>();
            (*tilec).data_size_needed = l_data_size;
            if opj_alloc_tile_component_data(tilec as OpjStubField) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Size of tile data exceeds system limits\n".as_ptr(),
                );
                return OPJ_FALSE;
            }
            compno += 1;
        }
    } else {
        compno = 0;
        while compno < (*(*p_tcd).image).numcomps {
            let tilec = (*(*(*p_tcd).tcd_image).tiles).comps.add(compno as usize);
            let image_comp =
                ((*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            if !(*p_tcd).used_component.is_null()
                && *(*p_tcd).used_component.add(compno as usize) == 0
            {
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
                    p_manager,
                    event::EVT_ERROR,
                    c"Invalid tilec->win_xxx values\n".as_ptr(),
                );
                return OPJ_FALSE;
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
        p_tcd as OpjStubField,
        p_src as OpjStubField,
        &mut l_data_read as *mut u32 as OpjStubField,
        p_max_length,
        p_cstr_index as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        return OPJ_FALSE;
    }
    if opj_tcd_t1_decode(p_tcd as OpjStubField, p_manager as OpjStubField) == 0 {
        return OPJ_FALSE;
    }

    if (*p_tcd).whole_tile_decoding == 0 {
        compno = 0;
        while compno < (*(*p_tcd).image).numcomps {
            let tilec = (*(*(*p_tcd).tcd_image).tiles).comps.add(compno as usize);
            let image_comp =
                ((*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            let res = (*tilec)
                .resolutions
                .add((*image_comp).resno_decoded as usize);
            let w = ((*res).win_x1 - (*res).win_x0) as usize;
            let h = ((*res).win_y1 - (*res).win_y0) as usize;

            opj_malloc::opj_aligned_free((*tilec).data_win as OpjStubField);
            (*tilec).data_win = ptr::null_mut();

            if !(*p_tcd).used_component.is_null()
                && *(*p_tcd).used_component.add(compno as usize) == 0
            {
                compno += 1;
                continue;
            }
            if w > 0 && h > 0 {
                if w > usize::MAX / h {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Size of tile data exceeds system limits\n".as_ptr(),
                    );
                    return OPJ_FALSE;
                }
                let mut l_data_size = w * h;
                if l_data_size > usize::MAX / size_of::<i32>() {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Size of tile data exceeds system limits\n".as_ptr(),
                    );
                    return OPJ_FALSE;
                }
                l_data_size *= size_of::<i32>();
                (*tilec).data_win = opj_malloc::opj_aligned_malloc(l_data_size) as *mut i32;
                if (*tilec).data_win.is_null() {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Size of tile data exceeds system limits\n".as_ptr(),
                    );
                    return OPJ_FALSE;
                }
            }
            compno += 1;
        }
    }

    if opj_tcd_dwt_decode(p_tcd as OpjStubField) == 0 {
        return OPJ_FALSE;
    }
    if opj_tcd_mct_decode(p_tcd as OpjStubField, p_manager as OpjStubField) == 0 {
        return OPJ_FALSE;
    }
    if opj_tcd_dc_level_shift_decode(p_tcd as OpjStubField) == 0 {
        return OPJ_FALSE;
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_update_tile_data` (openjpeg/src/lib/openjp2/tcd.c:1799).
pub unsafe fn opj_tcd_update_tile_data(
    p_tcd: OpjStubField,
    p_dest: OpjStubField,
    p_dest_length: u32,
) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let mut p_dest = p_dest as *mut u8;
    let l_data_size = opj_tcd_get_decoded_tile_size(p_tcd as OpjStubField, OPJ_TRUE);
    if l_data_size == u32::MAX || l_data_size > p_dest_length {
        return OPJ_FALSE;
    }

    let mut l_tilec = (*(*(*p_tcd).tcd_image).tiles).comps;
    let mut l_img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;
    let mut i = 0;
    while i < (*(*p_tcd).image).numcomps {
        let mut l_size_comp = (*l_img_comp).prec >> 3;
        let l_remaining = (*l_img_comp).prec & 7;
        let l_res = (*l_tilec)
            .resolutions
            .add((*l_img_comp).resno_decoded as usize);
        let (l_width, l_height, l_stride, l_src_data) = if (*p_tcd).whole_tile_decoding != 0 {
            let l_width = ((*l_res).x1 - (*l_res).x0) as u32;
            let l_height = ((*l_res).y1 - (*l_res).y0) as u32;
            let full_res = (*l_tilec)
                .resolutions
                .add(((*l_tilec).minimum_num_resolutions - 1) as usize);
            (
                l_width,
                l_height,
                ((*full_res).x1 - (*full_res).x0) as u32 - l_width,
                (*l_tilec).data,
            )
        } else {
            (
                (*l_res).win_x1 - (*l_res).win_x0,
                (*l_res).win_y1 - (*l_res).win_y0,
                0,
                (*l_tilec).data_win,
            )
        };

        if l_remaining != 0 {
            l_size_comp += 1;
        }
        if l_size_comp == 3 {
            l_size_comp = 4;
        }

        if l_size_comp == 1 {
            let mut l_dest_ptr = p_dest as *mut i8;
            let mut l_src_ptr = l_src_data;
            let mut j = 0;
            while j < l_height {
                let mut k = 0;
                while k < l_width {
                    *l_dest_ptr = if (*l_img_comp).sgnd != 0 {
                        *l_src_ptr as i8
                    } else {
                        (*l_src_ptr & 0xff) as i8
                    };
                    l_dest_ptr = l_dest_ptr.add(1);
                    l_src_ptr = l_src_ptr.add(1);
                    k += 1;
                }
                l_src_ptr = l_src_ptr.add(l_stride as usize);
                j += 1;
            }
            p_dest = l_dest_ptr as *mut u8;
        } else if l_size_comp == 2 {
            let mut l_dest_ptr = p_dest as *mut i16;
            let mut l_src_ptr = l_src_data;
            let mut j = 0;
            while j < l_height {
                let mut k = 0;
                while k < l_width {
                    *l_dest_ptr = if (*l_img_comp).sgnd != 0 {
                        *l_src_ptr as i16
                    } else {
                        (*l_src_ptr & 0xffff) as i16
                    };
                    l_dest_ptr = l_dest_ptr.add(1);
                    l_src_ptr = l_src_ptr.add(1);
                    k += 1;
                }
                l_src_ptr = l_src_ptr.add(l_stride as usize);
                j += 1;
            }
            p_dest = l_dest_ptr as *mut u8;
        } else if l_size_comp == 4 {
            let mut l_dest_ptr = p_dest as *mut i32;
            let mut l_src_ptr = l_src_data;
            let mut j = 0;
            while j < l_height {
                ptr::copy_nonoverlapping(l_src_ptr, l_dest_ptr, l_width as usize);
                l_dest_ptr = l_dest_ptr.add(l_width as usize);
                l_src_ptr = l_src_ptr.add((l_width + l_stride) as usize);
                j += 1;
            }
            p_dest = l_dest_ptr as *mut u8;
        }

        l_img_comp = l_img_comp.add(1);
        l_tilec = l_tilec.add(1);
        i += 1;
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_free_tile` (openjpeg/src/lib/openjp2/tcd.c:1922).
pub unsafe fn opj_tcd_free_tile(p_tcd: OpjStubField) {
    let p_tcd = p_tcd as *mut opj_tcd;
    if p_tcd.is_null() || (*p_tcd).tcd_image.is_null() {
        return;
    }

    let l_tile = (*(*p_tcd).tcd_image).tiles;
    if l_tile.is_null() {
        return;
    }

    let mut l_tile_comp = (*l_tile).comps;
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
                            tgt::opj_tgt_destroy((*l_precinct).incltree);
                            (*l_precinct).incltree = 0;
                            tgt::opj_tgt_destroy((*l_precinct).imsbtree);
                            (*l_precinct).imsbtree = 0;
                            if (*p_tcd).m_is_decoder != 0 {
                                opj_tcd_code_block_dec_deallocate(l_precinct as OpjStubField);
                            } else {
                                opj_tcd_code_block_enc_deallocate(l_precinct as OpjStubField);
                            }
                            l_precinct = l_precinct.add(1);
                            precno += 1;
                        }

                        opj_malloc::opj_free((*l_band).precincts as OpjStubField);
                        (*l_band).precincts = ptr::null_mut();
                    }
                    l_band = l_band.add(1);
                    bandno += 1;
                }
                l_res = l_res.add(1);
                resno += 1;
            }

            opj_malloc::opj_free((*l_tile_comp).resolutions as OpjStubField);
            (*l_tile_comp).resolutions = ptr::null_mut();
        }

        if (*l_tile_comp).owns_data != 0 && !(*l_tile_comp).data.is_null() {
            opj_malloc::opj_aligned_free((*l_tile_comp).data as OpjStubField);
            (*l_tile_comp).data = ptr::null_mut();
            (*l_tile_comp).owns_data = 0;
            (*l_tile_comp).data_size = 0;
            (*l_tile_comp).data_size_needed = 0;
        }

        opj_malloc::opj_aligned_free((*l_tile_comp).data_win as OpjStubField);
        l_tile_comp = l_tile_comp.add(1);
        compno += 1;
    }

    opj_malloc::opj_free((*l_tile).comps as OpjStubField);
    (*l_tile).comps = ptr::null_mut();
    opj_malloc::opj_free((*(*p_tcd).tcd_image).tiles as OpjStubField);
    (*(*p_tcd).tcd_image).tiles = ptr::null_mut();
}

/// Original C function: `opj_tcd_t2_decode` (openjpeg/src/lib/openjp2/tcd.c:2009).
pub unsafe fn opj_tcd_t2_decode(
    p_tcd: OpjStubField,
    p_src_data: OpjStubField,
    p_data_read: OpjStubField,
    p_max_src_size: u32,
    p_cstr_index: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let p_src_data = p_src_data as *mut u8;
    let p_data_read = p_data_read as *mut u32;
    let p_cstr_index = p_cstr_index as *mut openjpeg::opj_codestream_info_v2;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_t2 = t2::opj_t2_create((*p_tcd).image, (*p_tcd).cp);
    if l_t2.is_null() {
        return OPJ_FALSE;
    }

    if t2::opj_t2_decode_packets(
        p_tcd,
        l_t2,
        (*p_tcd).tcd_tileno,
        (*(*p_tcd).tcd_image).tiles,
        p_src_data,
        p_data_read,
        p_max_src_size,
        p_cstr_index,
        p_manager,
    ) == 0
    {
        t2::opj_t2_destroy(l_t2);
        return OPJ_FALSE;
    }

    t2::opj_t2_destroy(l_t2);
    OPJ_TRUE
}

/// Original C function: `opj_tcd_t1_decode` (openjpeg/src/lib/openjp2/tcd.c:2044).
pub unsafe fn opj_tcd_t1_decode(p_tcd: OpjStubField, p_manager: OpjStubField) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tile_comp = (*l_tile).comps;
    let mut l_tccp = (*(*p_tcd).tcp).tccps as *mut j2k::opj_tccp;
    let mut ret = OPJ_TRUE;
    let mut check_pterm = OPJ_FALSE;
    let p_manager_mutex = thread::opj_mutex_create(());

    if (*(*p_tcd).tcp).num_layers_to_decode == (*(*p_tcd).tcp).numlayers
        && ((*l_tccp).cblksty & J2K_CCP_CBLKSTY_PTERM) != 0
    {
        check_pterm = OPJ_TRUE;
    }

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        if !(*p_tcd).used_component.is_null() && *(*p_tcd).used_component.add(compno as usize) == 0
        {
            l_tile_comp = l_tile_comp.add(1);
            l_tccp = l_tccp.add(1);
            compno += 1;
            continue;
        }

        t1::opj_t1_decode_cblks(
            p_tcd as OpjStubField,
            &mut ret,
            l_tile_comp as OpjStubField,
            l_tccp as OpjStubField,
            p_manager,
            p_manager_mutex,
            check_pterm,
        );
        if ret == 0 {
            break;
        }

        l_tile_comp = l_tile_comp.add(1);
        l_tccp = l_tccp.add(1);
        compno += 1;
    }

    thread::opj_thread_pool_wait_completion((*p_tcd).thread_pool, 0);
    if p_manager_mutex != 0 {
        thread::opj_mutex_destroy(p_manager_mutex);
    }
    ret
}

/// Original C function: `opj_tcd_dwt_decode` (openjpeg/src/lib/openjp2/tcd.c:2083).
pub unsafe fn opj_tcd_dwt_decode(p_tcd: OpjStubField) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tile_comp = (*l_tile).comps;
    let mut l_tccp = (*(*p_tcd).tcp).tccps as *mut j2k::opj_tccp;
    let mut l_img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        if !(*p_tcd).used_component.is_null() && *(*p_tcd).used_component.add(compno as usize) == 0
        {
            l_tile_comp = l_tile_comp.add(1);
            l_img_comp = l_img_comp.add(1);
            l_tccp = l_tccp.add(1);
            compno += 1;
            continue;
        }

        if (*l_tccp).qmfbid == 1 {
            if dwt::opj_dwt_decode(p_tcd, l_tile_comp, (*l_img_comp).resno_decoded + 1) == 0 {
                return OPJ_FALSE;
            }
        } else if dwt::opj_dwt_decode_real(
            p_tcd as OpjStubField,
            l_tile_comp as OpjStubField,
            (*l_img_comp).resno_decoded + 1,
        ) == 0
        {
            return OPJ_FALSE;
        }

        l_tile_comp = l_tile_comp.add(1);
        l_img_comp = l_img_comp.add(1);
        l_tccp = l_tccp.add(1);
        compno += 1;
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_mct_decode` (openjpeg/src/lib/openjp2/tcd.c:2114).
pub unsafe fn opj_tcd_mct_decode(p_tcd: OpjStubField, p_manager: OpjStubField) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let l_tcp = (*p_tcd).tcp;
    let mut l_tile_comp = (*l_tile).comps;

    if (*l_tcp).mct == 0 || !(*p_tcd).used_component.is_null() {
        return OPJ_TRUE;
    }

    let l_samples = if (*p_tcd).whole_tile_decoding != 0 {
        let res_comp0 = (*(*l_tile).comps)
            .resolutions
            .add((*l_tile_comp).minimum_num_resolutions as usize - 1);
        let samples = ((*res_comp0).x1 - (*res_comp0).x0) as usize
            * ((*res_comp0).y1 - (*res_comp0).y0) as usize;
        if (*l_tile).numcomps >= 3 {
            if (*l_tile_comp).minimum_num_resolutions
                != (*(*l_tile).comps.add(1)).minimum_num_resolutions
                || (*l_tile_comp).minimum_num_resolutions
                    != (*(*l_tile).comps.add(2)).minimum_num_resolutions
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Tiles don't all have the same dimension. Skip the MCT step.\n".as_ptr(),
                );
                return OPJ_FALSE;
            }
            let res_comp1 = (*(*l_tile).comps.add(1))
                .resolutions
                .add((*l_tile_comp).minimum_num_resolutions as usize - 1);
            let res_comp2 = (*(*l_tile).comps.add(2))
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
                    p_manager,
                    event::EVT_ERROR,
                    c"Tiles don't all have the same dimension. Skip the MCT step.\n".as_ptr(),
                );
                return OPJ_FALSE;
            }
        }
        samples
    } else {
        let img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;
        let res_comp0 = (*(*l_tile).comps)
            .resolutions
            .add((*img_comp).resno_decoded as usize);
        let samples = ((*res_comp0).win_x1 - (*res_comp0).win_x0) as usize
            * ((*res_comp0).win_y1 - (*res_comp0).win_y0) as usize;
        if (*l_tile).numcomps >= 3 {
            let res_comp1 = (*(*l_tile).comps.add(1))
                .resolutions
                .add((*img_comp.add(1)).resno_decoded as usize);
            let res_comp2 = (*(*l_tile).comps.add(2))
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
                    p_manager,
                    event::EVT_ERROR,
                    c"Tiles don't all have the same dimension. Skip the MCT step.\n".as_ptr(),
                );
                return OPJ_FALSE;
            }
        }
        samples
    };

    if (*l_tile).numcomps >= 3 {
        if (*l_tcp).mct == 2 {
            if (*l_tcp).m_mct_decoding_matrix.is_null() {
                return OPJ_TRUE;
            }
            let l_data = opj_malloc::opj_malloc((*l_tile).numcomps as usize * size_of::<*mut u8>())
                as *mut *mut u8;
            if l_data.is_null() {
                return OPJ_FALSE;
            }
            let mut i = 0;
            while i < (*l_tile).numcomps {
                *l_data.add(i as usize) = if (*p_tcd).whole_tile_decoding != 0 {
                    (*l_tile_comp).data as *mut u8
                } else {
                    (*l_tile_comp).data_win as *mut u8
                };
                l_tile_comp = l_tile_comp.add(1);
                i += 1;
            }
            if mct::opj_mct_decode_custom(
                (*l_tcp).m_mct_decoding_matrix as *mut u8,
                l_samples,
                l_data,
                (*l_tile).numcomps,
                (*((*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp)).sgnd,
            ) == 0
            {
                opj_malloc::opj_free(l_data as OpjStubField);
                return OPJ_FALSE;
            }
            opj_malloc::opj_free(l_data as OpjStubField);
        } else {
            let tccps = (*l_tcp).tccps as *mut j2k::opj_tccp;
            if (*tccps).qmfbid == 1 {
                if (*p_tcd).whole_tile_decoding != 0 {
                    mct::opj_mct_decode(
                        (*(*l_tile).comps.add(0)).data,
                        (*(*l_tile).comps.add(1)).data,
                        (*(*l_tile).comps.add(2)).data,
                        l_samples,
                    );
                } else {
                    mct::opj_mct_decode(
                        (*(*l_tile).comps.add(0)).data_win,
                        (*(*l_tile).comps.add(1)).data_win,
                        (*(*l_tile).comps.add(2)).data_win,
                        l_samples,
                    );
                }
            } else if (*p_tcd).whole_tile_decoding != 0 {
                mct::opj_mct_decode_real(
                    (*(*l_tile).comps.add(0)).data as *mut f32,
                    (*(*l_tile).comps.add(1)).data as *mut f32,
                    (*(*l_tile).comps.add(2)).data as *mut f32,
                    l_samples,
                );
            } else {
                mct::opj_mct_decode_real(
                    (*(*l_tile).comps.add(0)).data_win as *mut f32,
                    (*(*l_tile).comps.add(1)).data_win as *mut f32,
                    (*(*l_tile).comps.add(2)).data_win as *mut f32,
                    l_samples,
                );
            }
        }
    } else {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Number of components is inconsistent with a MCT. Skip the MCT step.\n".as_ptr(),
        );
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_dc_level_shift_decode` (openjpeg/src/lib/openjp2/tcd.c:2265).
pub unsafe fn opj_tcd_dc_level_shift_decode(p_tcd: OpjStubField) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tile_comp = (*l_tile).comps;
    let mut l_tccp = (*(*p_tcd).tcp).tccps as *mut j2k::opj_tccp;
    let mut l_img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        if !(*p_tcd).used_component.is_null() && *(*p_tcd).used_component.add(compno as usize) == 0
        {
            l_img_comp = l_img_comp.add(1);
            l_tccp = l_tccp.add(1);
            l_tile_comp = l_tile_comp.add(1);
            compno += 1;
            continue;
        }

        let l_res = (*l_tile_comp)
            .resolutions
            .add((*l_img_comp).resno_decoded as usize);
        let (l_width, l_height, l_stride, mut l_current_ptr) = if (*p_tcd).whole_tile_decoding == 0
        {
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

    OPJ_TRUE
}

/// Original C function: `opj_tcd_code_block_dec_deallocate` (openjpeg/src/lib/openjp2/tcd.c:2361).
pub unsafe fn opj_tcd_code_block_dec_deallocate(p_precinct: OpjStubField) {
    let p_precinct = p_precinct as *mut opj_tcd_precinct;
    let mut l_code_block = (*p_precinct).cblks as *mut opj_tcd_cblk_dec;
    if !l_code_block.is_null() {
        let l_nb_code_blocks = (*p_precinct).block_size / size_of::<opj_tcd_cblk_dec>() as u32;
        let mut cblkno = 0;
        while cblkno < l_nb_code_blocks {
            if !(*l_code_block).segs.is_null() {
                opj_malloc::opj_free((*l_code_block).segs as OpjStubField);
                (*l_code_block).segs = ptr::null_mut();
            }

            if !(*l_code_block).chunks.is_null() {
                opj_malloc::opj_free((*l_code_block).chunks as OpjStubField);
                (*l_code_block).chunks = ptr::null_mut();
            }

            opj_malloc::opj_aligned_free((*l_code_block).decoded_data as OpjStubField);
            (*l_code_block).decoded_data = ptr::null_mut();

            l_code_block = l_code_block.add(1);
            cblkno += 1;
        }

        opj_malloc::opj_free((*p_precinct).cblks as OpjStubField);
        (*p_precinct).cblks = ptr::null_mut();
    }
}

/// Original C function: `opj_tcd_code_block_enc_deallocate` (openjpeg/src/lib/openjp2/tcd.c:2403).
pub unsafe fn opj_tcd_code_block_enc_deallocate(p_precinct: OpjStubField) {
    let p_precinct = p_precinct as *mut opj_tcd_precinct;
    let mut l_code_block = (*p_precinct).cblks as *mut opj_tcd_cblk_enc;
    if !l_code_block.is_null() {
        let l_nb_code_blocks = (*p_precinct).block_size / size_of::<opj_tcd_cblk_enc>() as u32;
        let mut cblkno = 0;
        while cblkno < l_nb_code_blocks {
            if !(*l_code_block).data.is_null() {
                opj_malloc::opj_free((*l_code_block).data.sub(1) as OpjStubField);
                (*l_code_block).data = ptr::null_mut();
            }

            if !(*l_code_block).layers.is_null() {
                opj_malloc::opj_free((*l_code_block).layers as OpjStubField);
                (*l_code_block).layers = ptr::null_mut();
            }

            if !(*l_code_block).passes.is_null() {
                opj_malloc::opj_free((*l_code_block).passes as OpjStubField);
                (*l_code_block).passes = ptr::null_mut();
            }
            l_code_block = l_code_block.add(1);
            cblkno += 1;
        }

        opj_malloc::opj_free((*p_precinct).cblks as OpjStubField);
        (*p_precinct).cblks = ptr::null_mut();
    }
}

/// Original C function: `opj_tcd_get_encoder_input_buffer_size` (openjpeg/src/lib/openjp2/tcd.c:2438).
pub unsafe fn opj_tcd_get_encoder_input_buffer_size(p_tcd: OpjStubField) -> usize {
    let p_tcd = p_tcd as *mut opj_tcd;
    let mut l_data_size = 0usize;
    let mut l_tilec = (*(*(*p_tcd).tcd_image).tiles).comps;
    let mut l_img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;
    let mut i = 0;

    while i < (*(*p_tcd).image).numcomps {
        let mut l_size_comp = (*l_img_comp).prec >> 3;
        let l_remaining = (*l_img_comp).prec & 7;

        if l_remaining != 0 {
            l_size_comp += 1;
        }

        if l_size_comp == 3 {
            l_size_comp = 4;
        }

        l_data_size += l_size_comp as usize
            * (((*l_tilec).x1 - (*l_tilec).x0) as usize * ((*l_tilec).y1 - (*l_tilec).y0) as usize);
        l_img_comp = l_img_comp.add(1);
        l_tilec = l_tilec.add(1);
        i += 1;
    }

    l_data_size
}

/// Original C function: `opj_tcd_dc_level_shift_encode` (openjpeg/src/lib/openjp2/tcd.c:2469).
pub unsafe fn opj_tcd_dc_level_shift_encode(p_tcd: OpjStubField) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tile_comp = (*l_tile).comps;
    let mut l_tccp = (*(*p_tcd).tcp).tccps as *mut j2k::opj_tccp;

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

    OPJ_TRUE
}

/// Original C function: `opj_tcd_mct_encode` (openjpeg/src/lib/openjp2/tcd.c:2507).
pub unsafe fn opj_tcd_mct_encode(p_tcd: OpjStubField) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tile_comp = (*(*(*p_tcd).tcd_image).tiles).comps;
    let samples = ((*l_tile_comp).x1 - (*l_tile_comp).x0) as usize
        * ((*l_tile_comp).y1 - (*l_tile_comp).y0) as usize;
    let l_tcp = (*p_tcd).tcp;

    if (*(*p_tcd).tcp).mct == 0 {
        return OPJ_TRUE;
    }

    if (*(*p_tcd).tcp).mct == 2 {
        if (*(*p_tcd).tcp).m_mct_coding_matrix.is_null() {
            return OPJ_TRUE;
        }

        let l_data = opj_malloc::opj_malloc((*l_tile).numcomps as usize * size_of::<*mut u8>())
            as *mut *mut u8;
        if l_data.is_null() {
            return OPJ_FALSE;
        }

        let mut i = 0;
        while i < (*l_tile).numcomps {
            *l_data.add(i as usize) = (*l_tile_comp).data as *mut u8;
            l_tile_comp = l_tile_comp.add(1);
            i += 1;
        }

        if mct::opj_mct_encode_custom(
            (*(*p_tcd).tcp).m_mct_coding_matrix as *mut u8,
            samples,
            l_data,
            (*l_tile).numcomps,
            (*((*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp)).sgnd,
        ) == 0
        {
            opj_malloc::opj_free(l_data as OpjStubField);
            return OPJ_FALSE;
        }

        opj_malloc::opj_free(l_data as OpjStubField);
    } else if (*((*l_tcp).tccps as *mut j2k::opj_tccp)).qmfbid == 0 {
        mct::opj_mct_encode_real(
            (*(*l_tile).comps.add(0)).data as *mut f32,
            (*(*l_tile).comps.add(1)).data as *mut f32,
            (*(*l_tile).comps.add(2)).data as *mut f32,
            samples,
        );
    } else {
        mct::opj_mct_encode(
            (*(*l_tile).comps.add(0)).data,
            (*(*l_tile).comps.add(1)).data,
            (*(*l_tile).comps.add(2)).data,
            samples,
        );
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_dwt_encode` (openjpeg/src/lib/openjp2/tcd.c:2565).
pub unsafe fn opj_tcd_dwt_encode(p_tcd: OpjStubField) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let l_tile = (*(*p_tcd).tcd_image).tiles;
    let mut l_tile_comp = (*(*(*p_tcd).tcd_image).tiles).comps;
    let mut l_tccp = (*(*p_tcd).tcp).tccps as *mut j2k::opj_tccp;

    let mut compno = 0;
    while compno < (*l_tile).numcomps {
        if (*l_tccp).qmfbid == 1 {
            if dwt::opj_dwt_encode(p_tcd, l_tile_comp) == 0 {
                return OPJ_FALSE;
            }
        } else if (*l_tccp).qmfbid == 0 && dwt::opj_dwt_encode_real(p_tcd, l_tile_comp) == 0 {
            return OPJ_FALSE;
        }

        l_tile_comp = l_tile_comp.add(1);
        l_tccp = l_tccp.add(1);
        compno += 1;
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_t1_encode` (openjpeg/src/lib/openjp2/tcd.c:2590).
pub unsafe fn opj_tcd_t1_encode(p_tcd: OpjStubField) -> i32 {
    let p_tcd_ptr = p_tcd as *mut opj_tcd;
    let l_tcp = (*p_tcd_ptr).tcp;
    let (l_mct_norms, l_mct_numcomps) = if (*l_tcp).mct == 1 {
        let tccps = (*l_tcp).tccps as *mut j2k::opj_tccp;
        if (*tccps).qmfbid == 0 {
            (mct::opj_mct_get_mct_norms_real(), 3)
        } else {
            (mct::opj_mct_get_mct_norms(), 3)
        }
    } else {
        (
            (*l_tcp).mct_norms as *const f64,
            (*(*p_tcd_ptr).image).numcomps,
        )
    };

    t1::opj_t1_encode_cblks(
        p_tcd,
        (*(*p_tcd_ptr).tcd_image).tiles as OpjStubField,
        l_tcp as OpjStubField,
        l_mct_norms as *const f64,
        l_mct_numcomps,
    )
}

/// Original C function: `opj_tcd_t2_encode` (openjpeg/src/lib/openjp2/tcd.c:2616).
pub unsafe fn opj_tcd_t2_encode(
    p_tcd: OpjStubField,
    p_dest_data: *mut u8,
    p_data_written: *mut u32,
    p_max_dest_size: u32,
    p_cstr_info: OpjStubField,
    p_marker_info: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let p_cstr_info = p_cstr_info as *mut openjpeg::opj_codestream_info;
    let p_marker_info = p_marker_info as *mut opj_tcd_marker_info;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_t2 = t2::opj_t2_create((*p_tcd).image, (*p_tcd).cp);
    if l_t2.is_null() {
        return OPJ_FALSE;
    }

    if t2::opj_t2_encode_packets(
        l_t2,
        (*p_tcd).tcd_tileno,
        (*(*p_tcd).tcd_image).tiles,
        (*(*p_tcd).tcp).numlayers,
        p_dest_data,
        p_data_written,
        p_max_dest_size,
        p_cstr_info,
        p_marker_info,
        (*p_tcd).tp_num,
        (*p_tcd).tp_pos,
        (*p_tcd).cur_pino,
        FINAL_PASS,
        p_manager,
    ) == 0
    {
        t2::opj_t2_destroy(l_t2);
        return OPJ_FALSE;
    }

    t2::opj_t2_destroy(l_t2);
    OPJ_TRUE
}

/// Original C function: `opj_tcd_rate_allocate_encode` (openjpeg/src/lib/openjp2/tcd.c:2657).
pub unsafe fn opj_tcd_rate_allocate_encode(
    p_tcd: OpjStubField,
    p_dest_data: *mut u8,
    p_max_dest_size: u32,
    p_cstr_info: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_tcd_ptr = p_tcd as *mut opj_tcd;
    let l_cp = (*p_tcd_ptr).cp;
    let mut l_nb_written = 0u32;
    let p_cstr_info = p_cstr_info as *mut openjpeg::opj_codestream_info;

    if !p_cstr_info.is_null() {
        (*p_cstr_info).index_write = 0;
    }

    let l_enc = &raw const (*l_cp).m_specific_param.m_enc;
    if (*l_enc).m_quality_layer_alloc_strategy == RATE_DISTORTION_RATIO
        || (*l_enc).m_quality_layer_alloc_strategy == FIXED_DISTORTION_RATIO
    {
        if opj_tcd_rateallocate(
            p_tcd,
            p_dest_data,
            &mut l_nb_written,
            p_max_dest_size,
            p_cstr_info as OpjStubField,
            p_manager,
        ) == 0
        {
            return OPJ_FALSE;
        }
    } else {
        opj_tcd_rateallocate_fixed(p_tcd);
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_copy_tile_data` (openjpeg/src/lib/openjp2/tcd.c:2687).
pub unsafe fn opj_tcd_copy_tile_data(
    p_tcd: OpjStubField,
    p_src: OpjStubField,
    p_src_length: usize,
) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let mut p_src = p_src as *mut u8;
    let l_data_size = opj_tcd_get_encoder_input_buffer_size(p_tcd as OpjStubField);
    if l_data_size != p_src_length {
        return OPJ_FALSE;
    }

    let mut l_tilec = (*(*(*p_tcd).tcd_image).tiles).comps;
    let mut l_img_comp = (*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp;
    let mut i = 0;
    while i < (*(*p_tcd).image).numcomps {
        let mut l_size_comp = (*l_img_comp).prec >> 3;
        let l_remaining = (*l_img_comp).prec & 7;
        let l_nb_elem =
            ((*l_tilec).x1 - (*l_tilec).x0) as usize * ((*l_tilec).y1 - (*l_tilec).y0) as usize;

        if l_remaining != 0 {
            l_size_comp += 1;
        }

        if l_size_comp == 3 {
            l_size_comp = 4;
        }

        if l_size_comp == 1 {
            let mut l_src_ptr = p_src as *mut i8;
            let mut l_dest_ptr = (*l_tilec).data;
            let mut j = 0;
            if (*l_img_comp).sgnd != 0 {
                while j < l_nb_elem {
                    *l_dest_ptr = *l_src_ptr as i32;
                    l_dest_ptr = l_dest_ptr.add(1);
                    l_src_ptr = l_src_ptr.add(1);
                    j += 1;
                }
            } else {
                while j < l_nb_elem {
                    *l_dest_ptr = (*l_src_ptr as i32) & 0xff;
                    l_dest_ptr = l_dest_ptr.add(1);
                    l_src_ptr = l_src_ptr.add(1);
                    j += 1;
                }
            }
            p_src = l_src_ptr as *mut u8;
        } else if l_size_comp == 2 {
            let mut l_src_ptr = p_src as *mut i16;
            let mut l_dest_ptr = (*l_tilec).data;
            let mut j = 0;
            if (*l_img_comp).sgnd != 0 {
                while j < l_nb_elem {
                    *l_dest_ptr = *l_src_ptr as i32;
                    l_dest_ptr = l_dest_ptr.add(1);
                    l_src_ptr = l_src_ptr.add(1);
                    j += 1;
                }
            } else {
                while j < l_nb_elem {
                    *l_dest_ptr = (*l_src_ptr as i32) & 0xffff;
                    l_dest_ptr = l_dest_ptr.add(1);
                    l_src_ptr = l_src_ptr.add(1);
                    j += 1;
                }
            }
            p_src = l_src_ptr as *mut u8;
        } else if l_size_comp == 4 {
            let mut l_src_ptr = p_src as *mut i32;
            let mut l_dest_ptr = (*l_tilec).data;
            let mut j = 0;
            while j < l_nb_elem {
                *l_dest_ptr = *l_src_ptr;
                l_dest_ptr = l_dest_ptr.add(1);
                l_src_ptr = l_src_ptr.add(1);
                j += 1;
            }
            p_src = l_src_ptr as *mut u8;
        }

        l_img_comp = l_img_comp.add(1);
        l_tilec = l_tilec.add(1);
        i += 1;
    }

    OPJ_TRUE
}

/// Original C function: `opj_tcd_is_band_empty` (openjpeg/src/lib/openjp2/tcd.c:2775).
pub unsafe fn opj_tcd_is_band_empty(band: OpjStubField) -> i32 {
    let band = band as *mut opj_tcd_band;
    (((*band).x1 - (*band).x0 == 0) || ((*band).y1 - (*band).y0 == 0)) as i32
}

/// Original C function: `opj_tcd_is_subband_area_of_interest` (openjpeg/src/lib/openjp2/tcd.c:2780).
pub unsafe fn opj_tcd_is_subband_area_of_interest(
    tcd: OpjStubField,
    compno: u32,
    resno: u32,
    bandno: u32,
    band_x0: u32,
    band_y0: u32,
    band_x1: u32,
    band_y1: u32,
) -> i32 {
    let tcd = tcd as *mut opj_tcd;
    let tccp = ((*(*tcd).tcp).tccps as *mut j2k::opj_tccp).add(compno as usize);
    let filter_margin = if (*tccp).qmfbid == 1 { 2 } else { 3 };
    let tilec = (*(*(*tcd).tcd_image).tiles).comps.add(compno as usize);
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

    (band_x0 < tbx1 && band_y0 < tby1 && band_x1 > tbx0 && band_y1 > tby0) as i32
}

/// Original C function: `opj_tcd_is_whole_tilecomp_decoding` (openjpeg/src/lib/openjp2/tcd.c:2868).
pub unsafe fn opj_tcd_is_whole_tilecomp_decoding(p_tcd: OpjStubField, compno: u32) -> i32 {
    let p_tcd = p_tcd as *mut opj_tcd;
    let tilec = (*(*(*p_tcd).tcd_image).tiles).comps.add(compno as usize);
    let image_comp =
        ((*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
    let tcx0 = opj_intmath::opj_uint_max(
        (*tilec).x0 as u32,
        opj_intmath::opj_uint_ceildiv((*p_tcd).win_x0, (*image_comp).dx),
    );
    let tcy0 = opj_intmath::opj_uint_max(
        (*tilec).y0 as u32,
        opj_intmath::opj_uint_ceildiv((*p_tcd).win_y0, (*image_comp).dy),
    );
    let tcx1 = opj_intmath::opj_uint_min(
        (*tilec).x1 as u32,
        opj_intmath::opj_uint_ceildiv((*p_tcd).win_x1, (*image_comp).dx),
    );
    let tcy1 = opj_intmath::opj_uint_min(
        (*tilec).y1 as u32,
        opj_intmath::opj_uint_ceildiv((*p_tcd).win_y1, (*image_comp).dy),
    );

    let shift = (*tilec).numresolutions - (*tilec).minimum_num_resolutions;
    (tcx0 >= (*tilec).x0 as u32
        && tcy0 >= (*tilec).y0 as u32
        && tcx1 <= (*tilec).x1 as u32
        && tcy1 <= (*tilec).y1 as u32
        && (shift >= 32
            || (((tcx0 - (*tilec).x0 as u32) >> shift) == 0
                && ((tcy0 - (*tilec).y0 as u32) >> shift) == 0
                && (((*tilec).x1 as u32 - tcx1) >> shift) == 0
                && (((*tilec).y1 as u32 - tcy1) >> shift) == 0))) as i32
}

/// Original C function: `opj_tcd_marker_info_create` (openjpeg/src/lib/openjp2/tcd.c:2904).
pub unsafe fn opj_tcd_marker_info_create(need_plt: i32) -> OpjStubField {
    let l_tcd_marker_info =
        opj_malloc::opj_calloc(1, size_of::<opj_tcd_marker_info>()) as *mut opj_tcd_marker_info;
    if l_tcd_marker_info.is_null() {
        return 0;
    }

    (*l_tcd_marker_info).need_plt = need_plt;

    l_tcd_marker_info as OpjStubField
}

/// Original C function: `opj_tcd_marker_info_destroy` (openjpeg/src/lib/openjp2/tcd.c:2919).
pub unsafe fn opj_tcd_marker_info_destroy(p_tcd_marker_info: OpjStubField) {
    let p_tcd_marker_info = p_tcd_marker_info as *mut opj_tcd_marker_info;
    if !p_tcd_marker_info.is_null() {
        opj_malloc::opj_free((*p_tcd_marker_info).p_packet_size as OpjStubField);
        opj_malloc::opj_free(p_tcd_marker_info as OpjStubField);
    }
}
