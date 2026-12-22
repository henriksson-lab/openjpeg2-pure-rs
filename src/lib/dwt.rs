//! Discrete wavelet transform: reversible 5/3 and irreversible 9/7, forward and inverse.
//!
//! Translated from the OpenJPEG core module `dwt`.

use super::{j2k, sparse_array, tcd, thread};
use core::mem::size_of;
use std::ptr::NonNull;

// Translation scaffold for OpenJPEG core module `dwt`.

const NB_ELTS_V8: usize = 8;
const PARALLEL_COLS_53: usize = 8;

/// Errors returned by discrete wavelet transform setup or execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DwtError {
    BufferSizeOverflow,
    SparseArray,
    /// The tile-component / resolution geometry violates an invariant the
    /// transform relies on (negative or inverted bounds, a level whose low-pass
    /// size does not match the previous resolution, a level wider than the row
    /// stride, a sample buffer too small for the decoded resolutions, ...).
    InvalidGeometry,
    /// A transform job could not be queued on the worker pool.
    ThreadPool,
}

/// Scope guard for one batch of DWT pool jobs.
///
/// Jobs hold raw pointers into the tile sample buffer (and own their scratch),
/// so they must all have finished before the submitting frame can touch or
/// free that buffer. [`DwtJobs::finish`] waits and reports a worker panic; the
/// `Drop` impl waits as well, so jobs never outlive the frame even if the
/// submitting thread unwinds or returns early.
struct DwtJobs(Option<NonNull<thread::RustThreadPool>>);

impl DwtJobs {
    /// Starts a batch, discarding a stale panic flag from an earlier operation.
    fn new(tp: Option<NonNull<thread::RustThreadPool>>) -> Self {
        // SAFETY: `tp` is a live view of the pool owned by the codec, which
        // outlives every DWT call.
        let _ = thread::opj_thread_pool_take_job_panicked(tp.map(|tp| unsafe { tp.as_ref() }));
        DwtJobs(tp)
    }

    /// Waits for every queued job; `Err(ThreadPool)` if one of them panicked.
    fn finish(self) -> Result<(), DwtError> {
        let tp = self.0;
        drop(self);
        // SAFETY: as in `new`.
        if thread::opj_thread_pool_take_job_panicked(tp.map(|tp| unsafe { tp.as_ref() })) {
            Err(DwtError::ThreadPool)
        } else {
            Ok(())
        }
    }
}

impl Drop for DwtJobs {
    fn drop(&mut self) {
        // SAFETY: as in `new`.
        thread::opj_thread_pool_wait_completion(self.0.map(|tp| unsafe { tp.as_ref() }), 0);
    }
}

const OPJ_DWT_ALPHA: f32 = -1.586_134_3;
const OPJ_DWT_BETA: f32 = -0.052980118;
const OPJ_DWT_GAMMA: f32 = 0.882_911_1;
const OPJ_DWT_DELTA: f32 = 0.443_506_87;
const OPJ_K: f32 = 1.230_174_1;
const OPJ_INVK: f32 = 1.0 / 1.230_174_1;

const OPJ_DWT_NORMS: [[f64; 10]; 4] = [
    [
        1.000, 1.500, 2.750, 5.375, 10.68, 21.34, 42.67, 85.33, 170.7, 341.3,
    ],
    [
        1.038, 1.592, 2.919, 5.703, 11.33, 22.64, 45.25, 90.48, 180.9, 0.0,
    ],
    [
        1.038, 1.592, 2.919, 5.703, 11.33, 22.64, 45.25, 90.48, 180.9, 0.0,
    ],
    [
        0.7186, 0.9218, 1.586, 3.043, 6.019, 12.01, 24.00, 47.97, 95.93, 0.0,
    ],
];

const OPJ_DWT_NORMS_REAL: [[f64; 10]; 4] = [
    [
        1.000, 1.965, 4.177, 8.403, 16.90, 33.84, 67.69, 135.3, 270.6, 540.9,
    ],
    [
        2.022, 3.989, 8.355, 17.04, 34.27, 68.63, 137.3, 274.6, 549.0, 0.0,
    ],
    [
        2.022, 3.989, 8.355, 17.04, 34.27, 68.63, 137.3, 274.6, 549.0, 0.0,
    ],
    [
        2.080, 3.865, 8.307, 17.18, 34.71, 69.59, 139.3, 278.6, 557.2, 0.0,
    ],
];

/// Integer 5-3 wavelet line workspace and split low/high dimensions.
#[derive(Clone, Debug, Default)]
pub struct DwtLocal {
    /// Line scratch. In the non-threaded 2D paths, where C shares one buffer
    /// between the horizontal and vertical pass (`v.mem = h.mem`), the single
    /// allocation is moved between `h` and `v` (`core::mem::swap`) instead of
    /// being aliased through a raw pointer.
    pub mem_storage: Vec<i32>,
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
}

/// Floating-point 9-7 wavelet vector workspace and active window bounds.
#[derive(Clone, Debug, Default)]
pub struct V8DwtLocal {
    /// Vector scratch. As for `DwtLocal::mem_storage`, the non-threaded paths
    /// move one allocation between the horizontal and vertical local.
    pub wavelet_storage: Vec<V8>,
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
    pub win_l_x0: u32,
    pub win_l_x1: u32,
    pub win_h_x0: u32,
    pub win_h_x1: u32,
}

/// Fixed-width vector of 9-7 wavelet coefficients.
///
/// `repr(C)` so that a `[V8]` may be soundly viewed as `[f32]` / `[i32]`
/// (`NB_ELTS_V8` consecutive 4-byte lanes per element, no padding); the partial
/// 9/7 path stores float bits through the sparse array as `i32`, as C does.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct V8 {
    pub f: [f32; NB_ELTS_V8],
}

pub type opj_encode_and_deinterleave_v_fnptr_type =
    fn(&mut StridedCols<i32>, &mut [i32], u32, bool);
pub type opj_encode_and_deinterleave_h_one_row_fnptr_type = fn(&mut [i32], &mut [i32], u32, bool);

/// Horizontal 5-3 DWT encode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtEncodeHJob {
    pub h: DwtLocal,
    pub rw: u32,
    pub w: u32,
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`,
    /// owned by the tcd — NOT a local `_storage`. Set from `(*tilec).data`, so it
    /// can never be expressed as this job's own owned Vec.
    pub tiledp: *mut i32,
    pub min_j: u32,
    pub max_j: u32,
    pub p_function: opj_encode_and_deinterleave_h_one_row_fnptr_type,
}

/// Vertical 5-3 DWT encode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtEncodeVJob {
    pub v: DwtLocal,
    pub rh: u32,
    pub w: u32,
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`,
    /// owned by the tcd — NOT a local `_storage`. Set from `(*tilec).data`, so it
    /// can never be expressed as this job's own owned Vec.
    pub tiledp: *mut i32,
    pub min_j: u32,
    pub max_j: u32,
    pub p_encode_and_deinterleave_v: opj_encode_and_deinterleave_v_fnptr_type,
}

/// Horizontal 5-3 DWT decode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtDecodeHJob {
    pub h: DwtLocal,
    pub rw: u32,
    pub w: u32,
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`,
    /// owned by the tcd — NOT a local `_storage`. Set from `(*tilec).data`, so it
    /// can never be expressed as this job's own owned Vec.
    pub tiledp: *mut i32,
    pub min_j: u32,
    pub max_j: u32,
}

/// Vertical 5-3 DWT decode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtDecodeVJob {
    pub v: DwtLocal,
    pub rh: u32,
    pub w: u32,
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`,
    /// owned by the tcd — NOT a local `_storage`. Set from `(*tilec).data`, so it
    /// can never be expressed as this job's own owned Vec.
    pub tiledp: *mut i32,
    pub min_j: u32,
    pub max_j: u32,
}

/// Horizontal 9-7 DWT decode job executed over vectorized rows.
#[derive(Debug)]
pub struct Dwt97DecodeHJob {
    pub h: V8DwtLocal,
    pub rw: u32,
    pub w: u32,
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`
    /// (as f32), owned by the tcd — NOT a local `_storage`. `aj_len` records the
    /// in-bounds span, so this can never be expressed as this job's own Vec.
    pub aj: *mut f32,
    /// Number of f32 elements from `aj` to the end of the component buffer.
    pub aj_len: usize,
    pub nb_rows: u32,
}

/// Vertical 9-7 DWT decode job executed over vectorized columns.
#[derive(Debug)]
pub struct Dwt97DecodeVJob {
    pub v: V8DwtLocal,
    pub rh: u32,
    pub w: u32,
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`
    /// (as f32), owned by the tcd — NOT a local `_storage`. `aj_len` records the
    /// in-bounds span, so this can never be expressed as this job's own Vec.
    pub aj: *mut f32,
    /// Number of f32 elements from `aj` to the end of the component buffer.
    pub aj_len: usize,
    pub nb_columns: u32,
}

/// View a `V8` slice as its `f32` lanes.
#[inline]
fn v8_as_f32(w: &[V8]) -> &[f32] {
    // SAFETY: `V8` is `repr(C)` around `[f32; NB_ELTS_V8]` (size 32, align 4,
    // no padding), so `w` is exactly `w.len() * NB_ELTS_V8` initialised f32s.
    unsafe { core::slice::from_raw_parts(w.as_ptr().cast::<f32>(), w.len() * NB_ELTS_V8) }
}

/// Mutable variant of [`v8_as_f32`].
#[inline]
fn v8_as_f32_mut(w: &mut [V8]) -> &mut [f32] {
    // SAFETY: as `v8_as_f32`; the returned slice reborrows `w` exclusively.
    unsafe { core::slice::from_raw_parts_mut(w.as_mut_ptr().cast::<f32>(), w.len() * NB_ELTS_V8) }
}

/// Reinterpret an `i32` buffer as `f32`, as the C code does when it stores
/// 9/7 (irreversible) coefficients as float bit patterns in integer buffers
/// (`*(float*)ptr`). Shared by the DWT scratch and the tile-sample MCT paths.
#[inline]
pub(crate) fn i32_as_f32_mut(data: &mut [i32]) -> &mut [f32] {
    let len = data.len();
    // SAFETY: `i32` and `f32` have the same size and alignment and every bit
    // pattern is a valid value of both; the result reborrows `data`
    // exclusively for its lifetime and covers exactly the same elements.
    unsafe { core::slice::from_raw_parts_mut(data.as_mut_ptr().cast::<f32>(), len) }
}

/// View a `V8` slice as its lanes' bit patterns (`i32`), as the C code does
/// when it moves 9/7 float coefficients through the integer sparse array.
#[inline]
fn v8_as_i32(w: &[V8]) -> &[i32] {
    // SAFETY: as `v8_as_f32`; i32 and f32 have the same size/alignment and
    // every bit pattern is valid for both.
    unsafe { core::slice::from_raw_parts(w.as_ptr().cast::<i32>(), w.len() * NB_ELTS_V8) }
}

/// Mutable variant of [`v8_as_i32`].
#[inline]
fn v8_as_i32_mut(w: &mut [V8]) -> &mut [i32] {
    // SAFETY: as `v8_as_i32`; the returned slice reborrows `w` exclusively.
    unsafe { core::slice::from_raw_parts_mut(w.as_mut_ptr().cast::<i32>(), w.len() * NB_ELTS_V8) }
}

/// Width/height of a resolution, rejecting negative origins and inverted
/// bounds (the transform uses `x0 % 2` as the parity, which is only 0/1 for
/// non-negative origins).
fn res_dims(r: &tcd::opj_tcd_resolution) -> Result<(u32, u32), DwtError> {
    if r.x0 < 0 || r.y0 < 0 || r.x1 < r.x0 || r.y1 < r.y0 {
        return Err(DwtError::InvalidGeometry);
    }
    Ok(((r.x1 - r.x0) as u32, (r.y1 - r.y0) as u32))
}

/// Number of elements of a row-major buffer with row stride `stride` touched by
/// a `rw` x `rh` region anchored at its start.
fn region_extent(rw: u32, rh: u32, stride: u32) -> Result<usize, DwtError> {
    if rw > stride {
        return Err(DwtError::InvalidGeometry);
    }
    if rw == 0 || rh == 0 {
        return Ok(0);
    }
    (rh as usize - 1)
        .checked_mul(stride as usize)
        .and_then(|v| v.checked_add(rw as usize))
        .ok_or(DwtError::BufferSizeOverflow)
}

/// Validate the decomposition levels `resolutions` (lowest first) that a
/// transform walks, and return the largest buffer extent they touch with row
/// stride `stride` (`None` -- the sparse-array paths, which have no row
/// buffer -- skips the stride check and returns 0).
///
/// Invariants established for every level `r >= 1` (what the lifting kernels and
/// the SIMD fast paths index by):
/// * non-negative origin, `x1 >= x0`, `y1 >= y0`;
/// * the low-pass count of level `r` (`sn`) equals the size of level `r - 1`,
///   i.e. `sn == (len + 1 - cas) / 2` with `cas = origin & 1` -- the relation
///   produced by the ceil-division in tcd. Hence `dn = len - sn` is `sn` or
///   `sn +- 1` and never negative;
/// * `len <= stride`.
fn check_levels(
    resolutions: &[tcd::opj_tcd_resolution],
    stride: Option<u32>,
) -> Result<usize, DwtError> {
    // A sentinel stride (`u32::MAX`) would still feed `region_extent`, whose
    // `(rh - 1) * stride` overflows a 32-bit `usize` for any level with two
    // rows, failing every region decode on 32-bit targets.
    let extent_of = |rw: u32, rh: u32| match stride {
        Some(stride) => region_extent(rw, rh, stride),
        None => Ok(0),
    };
    let Some((first, rest)) = resolutions.split_first() else {
        return Err(DwtError::InvalidGeometry);
    };
    let (mut pw, mut ph) = res_dims(first)?;
    let mut extent = extent_of(pw, ph)?;
    for r in rest {
        let (rw, rh) = res_dims(r)?;
        let cas_x = (r.x0 & 1) as u32;
        let cas_y = (r.y0 & 1) as u32;
        // rw, rh <= i32::MAX, so `+ 1` cannot overflow.
        if pw != (rw + 1 - cas_x) / 2 || ph != (rh + 1 - cas_y) / 2 {
            return Err(DwtError::InvalidGeometry);
        }
        extent = extent.max(extent_of(rw, rh)?);
        pw = rw;
        ph = rh;
    }
    Ok(extent)
}

/// The decoded resolutions `0..numres` of a tile component, bounds-checked.
fn decoded_resolutions(
    tilec: &tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<&[tcd::opj_tcd_resolution], DwtError> {
    if numres == 0 || numres > tilec.numresolutions {
        return Err(DwtError::InvalidGeometry);
    }
    tilec
        .resolutions_storage
        .get(..numres as usize)
        .ok_or(DwtError::InvalidGeometry)
}

/// Copy of the level geometry the transforms read (resolution and band
/// bounds, windows), without the precinct / code-block tables: a plain
/// `to_vec()` deep-copies those, including every code-block's decoded samples
/// on the partial (region) path.
fn level_geometry(resolutions: &[tcd::opj_tcd_resolution]) -> Vec<tcd::opj_tcd_resolution> {
    resolutions
        .iter()
        .map(|r| tcd::opj_tcd_resolution {
            x0: r.x0,
            y0: r.y0,
            x1: r.x1,
            y1: r.y1,
            pw: r.pw,
            ph: r.ph,
            numbands: r.numbands,
            bands: r
                .bands
                .iter()
                .map(|b| tcd::opj_tcd_band {
                    x0: b.x0,
                    y0: b.y0,
                    x1: b.x1,
                    y1: b.y1,
                    bandno: b.bandno,
                    ..Default::default()
                })
                .collect(),
            win_x0: r.win_x0,
            win_y0: r.win_y0,
            win_x1: r.win_x1,
            win_y1: r.win_y1,
        })
        .collect()
}

/// Length in `i32` samples of the tile-component sample buffer `tilec.data`.
///
/// On decode (and on encode when the tile owns its samples) `data` is the
/// cached pointer of `data_storage`. On the encode path with `owns_data ==
/// false` it borrows the source image component's buffer, whose length tcd does
/// not record; that buffer is the image component (same geometry as the tile
/// component) so its length is taken as the tile-component area.
fn tile_data_len(tilec: &tcd::opj_tcd_tilecomp) -> Result<usize, DwtError> {
    if tilec.data.is_null() {
        return Err(DwtError::InvalidGeometry);
    }
    if core::ptr::eq(tilec.data, tilec.data_storage.as_ptr()) {
        return Ok(tilec.data_storage.len());
    }
    if tilec.x1 < tilec.x0 || tilec.y1 < tilec.y0 {
        return Err(DwtError::InvalidGeometry);
    }
    ((tilec.x1 - tilec.x0) as u32 as usize)
        .checked_mul((tilec.y1 - tilec.y0) as u32 as usize)
        .ok_or(DwtError::BufferSizeOverflow)
}

/// `rows` x `cols` block of adjacent columns inside a row-major buffer with row
/// stride `stride`, owned by one vertical-pass worker job.
///
/// Column jobs own disjoint column ranges of the same rows, so a single slice
/// spanning a job's strided extent would overlap the other jobs' columns (an
/// aliasing `&mut` across threads). This view instead only ever materialises
/// one row piece of `cols` elements at a time, all inside the job's columns.
pub struct StridedCols<T> {
    base: *mut T,
    stride: usize,
    rows: usize,
    cols: usize,
}

impl<T: Copy> StridedCols<T> {
    /// # Safety
    /// For every `r < rows`, `base + r * stride .. + cols` must be valid for
    /// reads and writes and not accessed by anyone else while the view lives.
    unsafe fn new(base: *mut T, stride: usize, rows: usize, cols: usize) -> Self {
        StridedCols {
            base,
            stride,
            rows,
            cols,
        }
    }

    #[inline]
    fn row(&self, r: usize) -> &[T] {
        assert!(r < self.rows);
        // SAFETY: in bounds and exclusively ours per the `new` contract.
        unsafe { core::slice::from_raw_parts(self.base.add(r * self.stride), self.cols) }
    }

    #[inline]
    fn row_mut(&mut self, r: usize) -> &mut [T] {
        assert!(r < self.rows);
        // SAFETY: as `row`; `&mut self` makes the returned piece unique.
        unsafe { core::slice::from_raw_parts_mut(self.base.add(r * self.stride), self.cols) }
    }

    /// Copy the block into `dst` (row-major, row stride `cols`).
    fn gather(&self, dst: &mut [T]) {
        for r in 0..self.rows {
            dst[r * self.cols..(r + 1) * self.cols].copy_from_slice(self.row(r));
        }
    }

    /// Copy `src` (row-major, row stride `cols`) back into the block.
    fn scatter(&mut self, src: &[T]) {
        for r in 0..self.rows {
            let cols = self.cols;
            self.row_mut(r)
                .copy_from_slice(&src[r * cols..(r + 1) * cols]);
        }
    }
}

/// Original C function: `opj_dwt_deinterleave_h` (openjpeg/src/lib/openjp2/dwt.c:231).
pub fn opj_dwt_deinterleave_h(a: &[i32], b: &mut [i32], dn: i32, sn: i32, cas: i32) {
    let mut dest = 0usize;
    let mut src = cas as usize;
    for _ in 0..sn {
        b[dest] = a[src];
        dest += 1;
        src += 2;
    }

    dest = sn as usize;
    src = (1 - cas) as usize;
    for _ in 0..dn {
        b[dest] = a[src];
        dest += 1;
        src += 2;
    }
}

// The scalar DwtLocal interleave/decode-1 path (opj_dwt_interleave_h/_v,
// opj_dwt_decode_1/_1_) was dead in this translation (superseded by the idwt53
// and v8 SIMD paths) and has been removed.

/// Original C function: `opj_idwt53_h_cas0` (openjpeg/src/lib/openjp2/dwt.c:386).
///
/// Thin dispatcher: prefers the AVX-512 / AVX2 kernels when available, otherwise
/// falls through to the bit-exact scalar reference. The horizontal reversible
/// 5/3 inverse lifting is data-parallel (each output depends only on input
/// samples plus adjacent evens), so the kernels vectorise the recurrence
/// directly; the head/tail boundary elements are handled with scalar code.
pub fn opj_idwt53_h_cas0(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    {
        // The kernels index unchecked; they are in bounds for exactly the cas0
        // split `sn == (len + 1) / 2` with `len` samples in both buffers.
        assert!(len > 1 && sn == (len + 1) / 2);
        assert!(tmp.len() >= len as usize && tiledp.len() >= len as usize);
        if std::is_x86_feature_detected!("avx512f") {
            // SAFETY: avx512f detected; buffer preconditions asserted above.
            unsafe {
                x86_simd::idwt53_h_cas0_avx512(tmp, sn, len, tiledp);
            }
            return;
        }
        if std::is_x86_feature_detected!("avx2") {
            // SAFETY: avx2 detected; buffer preconditions asserted above.
            unsafe {
                x86_simd::idwt53_h_cas0_avx2(tmp, sn, len, tiledp);
            }
            return;
        }
    }
    opj_idwt53_h_cas0_scalar(tmp, sn, len, tiledp);
}

/// Scalar reference for `opj_idwt53_h_cas0`; the SIMD kernels are bit-exact with
/// this. Original C function: `opj_idwt53_h_cas0` (openjpeg/src/lib/openjp2/dwt.c:386, `#else` branch).
pub fn opj_idwt53_h_cas0_scalar(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
    // in_even = tiledp[k]; in_odd = tiledp[sn + k]
    let sn = sn as usize;
    assert!(len > 1);

    // Coefficient arithmetic wraps (as the C code does in practice; release
    // builds behave identically) so corrupt codestreams cannot panic debug builds.
    let mut s1n = tiledp[0];
    let mut d1n = tiledp[sn];
    let mut s0n = s1n.wrapping_sub(d1n.wrapping_add(1) >> 1);
    let mut i = 0;
    let mut j = 1;
    while i < len - 3 {
        let d1c = d1n;
        let s0c = s0n;
        s1n = tiledp[j as usize];
        d1n = tiledp[sn + j as usize];
        s0n = s1n.wrapping_sub(d1c.wrapping_add(d1n).wrapping_add(2) >> 2);
        tmp[i as usize] = s0c;
        tmp[(i + 1) as usize] = d1c.wrapping_add(s0c.wrapping_add(s0n) >> 1);
        i += 2;
        j += 1;
    }

    tmp[i as usize] = s0n;
    if (len & 1) != 0 {
        tmp[(len - 1) as usize] =
            tiledp[((len - 1) / 2) as usize].wrapping_sub(d1n.wrapping_add(1) >> 1);
        tmp[(len - 2) as usize] = d1n.wrapping_add(s0n.wrapping_add(tmp[(len - 1) as usize]) >> 1);
    } else {
        tmp[(len - 1) as usize] = d1n.wrapping_add(s0n);
    }
    tiledp[..len as usize].copy_from_slice(&tmp[..len as usize]);
}

/// Original C function: `opj_idwt53_h_cas1` (openjpeg/src/lib/openjp2/dwt.c:595).
pub fn opj_idwt53_h_cas1(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
    // in_even = tiledp[sn + k]; in_odd = tiledp[k]
    let sn = sn as usize;
    assert!(len > 2);

    let mut s1 = tiledp[sn + 1];
    let mut dc = tiledp[0].wrapping_sub(tiledp[sn].wrapping_add(s1).wrapping_add(2) >> 2);
    tmp[0] = tiledp[sn].wrapping_add(dc);

    let mut i = 1;
    let mut j = 1;
    while i < len - 2 - if (len & 1) == 0 { 1 } else { 0 } {
        let s2 = tiledp[sn + (j + 1) as usize];
        let dn = tiledp[j as usize].wrapping_sub(s1.wrapping_add(s2).wrapping_add(2) >> 2);
        tmp[i as usize] = dc;
        tmp[(i + 1) as usize] = s1.wrapping_add(dn.wrapping_add(dc) >> 1);
        dc = dn;
        s1 = s2;
        i += 2;
        j += 1;
    }

    tmp[i as usize] = dc;
    if (len & 1) == 0 {
        let dn = tiledp[(len / 2 - 1) as usize].wrapping_sub(s1.wrapping_add(1) >> 1);
        tmp[(len - 2) as usize] = s1.wrapping_add(dn.wrapping_add(dc) >> 1);
        tmp[(len - 1) as usize] = dn;
    } else {
        tmp[(len - 1) as usize] = s1.wrapping_add(dc);
    }
    tiledp[..len as usize].copy_from_slice(&tmp[..len as usize]);
}

/// Original C function: `opj_idwt53_h` (openjpeg/src/lib/openjp2/dwt.c:671).
pub fn opj_idwt53_h(dwt: &mut DwtLocal, tiledp: &mut [i32]) {
    let sn = dwt.sn;
    let len = sn + dwt.dn;
    if dwt.cas == 0 {
        if len > 1 {
            opj_idwt53_h_cas0(
                &mut dwt.mem_storage[..len as usize],
                sn,
                len,
                &mut tiledp[..len as usize],
            );
        }
    } else if len == 1 {
        tiledp[0] /= 2;
    } else if len == 2 {
        let in_even = tiledp[sn as usize];
        let in_odd = tiledp[0];
        dwt.mem_storage[1] = in_odd.wrapping_sub(in_even.wrapping_add(1) >> 1);
        dwt.mem_storage[0] = in_even.wrapping_add(dwt.mem_storage[1]);
        tiledp[..len as usize].copy_from_slice(&dwt.mem_storage[..len as usize]);
    } else if len > 2 {
        opj_idwt53_h_cas1(
            &mut dwt.mem_storage[..len as usize],
            sn,
            len,
            &mut tiledp[..len as usize],
        );
    }
}

/// Original C function: `opj_idwt53_v_cas0_mcols_SIMD` (openjpeg/src/lib/openjp2/dwt.c:773).
///
/// Dispatches to an SSE2 kernel (pure integer add/sub/arithmetic-shift, bit-exact
/// with the scalar per-column path) when available; otherwise the scalar loop.
pub fn opj_idwt53_v_cas0_mcols_simd(
    tmp: &mut [i32],
    sn: i32,
    len: i32,
    tiledp_col: &mut [i32],
    stride: usize,
) {
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    if std::is_x86_feature_detected!("sse2") {
        assert!(len > 1 && sn == (len + 1) / 2);
        check_mcols_bufs(tmp, len, tiledp_col, stride);
        // SAFETY: sse2 detected; the kernel reads/writes rows `0..len` of
        // `PARALLEL_COLS_53` columns at stride `stride` (rows `sn..len` hold the
        // odd band for the exact cas0 split) and `PARALLEL_COLS_53 * len` of
        // `tmp`, all asserted in bounds above.
        unsafe {
            x86_simd::idwt53_v_cas0_mcols_sse2(tmp, sn, len, tiledp_col.as_mut_ptr(), stride)
        };
        return;
    }
    idwt53_v_cas0_mcols_scalar(tmp, sn, len, tiledp_col, stride);
}

fn idwt53_v_cas0_mcols_scalar(
    tmp: &mut [i32],
    sn: i32,
    len: i32,
    tiledp_col: &mut [i32],
    stride: usize,
) {
    for c in 0..PARALLEL_COLS_53 {
        opj_idwt3_v_cas0(
            &mut tmp[c * len as usize..(c + 1) * len as usize],
            sn,
            len,
            &mut tiledp_col[c..c + (len as usize - 1) * stride + 1],
            stride,
        );
    }
}

/// Original C function: `opj_idwt53_v_cas1_mcols_SIMD` (openjpeg/src/lib/openjp2/dwt.c:880).
///
/// Dispatches to an SSE2 kernel (bit-exact with the scalar per-column path) when
/// available; otherwise the scalar loop.
pub fn opj_idwt53_v_cas1_mcols_simd(
    tmp: &mut [i32],
    sn: i32,
    len: i32,
    tiledp_col: &mut [i32],
    stride: usize,
) {
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    if std::is_x86_feature_detected!("sse2") {
        assert!(len > 2 && sn == len / 2);
        check_mcols_bufs(tmp, len, tiledp_col, stride);
        // SAFETY: sse2 detected; as for the cas0 kernel with the exact cas1
        // split, buffers asserted in bounds above.
        unsafe {
            x86_simd::idwt53_v_cas1_mcols_sse2(tmp, sn, len, tiledp_col.as_mut_ptr(), stride)
        };
        return;
    }
    idwt53_v_cas1_mcols_scalar(tmp, sn, len, tiledp_col, stride);
}

/// Bounds the unchecked multi-column vertical kernels rely on: `len` rows of
/// `PARALLEL_COLS_53` contiguous columns at row stride `stride`, and a
/// `PARALLEL_COLS_53 * len` scratch.
#[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
#[inline]
fn check_mcols_bufs(tmp: &[i32], len: i32, tiledp_col: &[i32], stride: usize) {
    let len = len as usize;
    assert!(tmp.len() >= PARALLEL_COLS_53 * len);
    let need = (len - 1)
        .checked_mul(stride)
        .and_then(|v| v.checked_add(PARALLEL_COLS_53));
    assert!(matches!(need, Some(n) if n <= tiledp_col.len()));
}

fn idwt53_v_cas1_mcols_scalar(
    tmp: &mut [i32],
    sn: i32,
    len: i32,
    tiledp_col: &mut [i32],
    stride: usize,
) {
    for c in 0..PARALLEL_COLS_53 {
        opj_idwt3_v_cas1(
            &mut tmp[c * len as usize..(c + 1) * len as usize],
            sn,
            len,
            &mut tiledp_col[c..c + (len as usize - 1) * stride + 1],
            stride,
        );
    }
}

/// Vertical inverse 5/3 of `PARALLEL_COLS_53` columns addressed by a raw base
/// pointer, for the column worker jobs (which must not form slices spanning
/// other jobs' columns, see `StridedCols`). Returns `false`, doing nothing,
/// when no SIMD kernel applies (the caller then takes the generic path).
///
/// # Safety
/// For every row `r < sn + dn`, `base + r * stride .. + PARALLEL_COLS_53` must
/// be valid for reads and writes and not accessed concurrently by others.
#[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
unsafe fn idwt53_v_mcols_raw(dwt: &mut DwtLocal, base: *mut i32, stride: usize) -> bool {
    let (sn, len) = (dwt.sn, dwt.sn + dwt.dn);
    if !std::is_x86_feature_detected!("sse2") {
        return false;
    }
    let Some(tmp) = dwt
        .mem_storage
        .get_mut(..PARALLEL_COLS_53 * len.max(0) as usize)
    else {
        return false;
    };
    if dwt.cas == 0 && len > 1 {
        assert!(sn == (len + 1) / 2);
        // SAFETY: sse2 detected; exact cas0 split, `tmp` sized above, tile
        // rows per the function contract.
        unsafe { x86_simd::idwt53_v_cas0_mcols_sse2(tmp, sn, len, base, stride) };
        true
    } else if dwt.cas != 0 && len > 2 {
        assert!(sn == len / 2);
        // SAFETY: as above for the cas1 split.
        unsafe { x86_simd::idwt53_v_cas1_mcols_sse2(tmp, sn, len, base, stride) };
        true
    } else {
        false
    }
}

/// Original C function: `opj_idwt3_v_cas0` (openjpeg/src/lib/openjp2/dwt.c:998).
pub fn opj_idwt3_v_cas0(tmp: &mut [i32], sn: i32, len: i32, tiledp_col: &mut [i32], stride: usize) {
    assert!(len > 1);
    let sn = sn as usize;
    let mut s1n = tiledp_col[0];
    let mut d1n = tiledp_col[sn * stride];
    let mut s0n = s1n.wrapping_sub(d1n.wrapping_add(1) >> 1);

    let mut i = 0;
    let mut j = 0;
    while i < len - 3 {
        let d1c = d1n;
        let s0c = s0n;
        s1n = tiledp_col[(j + 1) as usize * stride];
        d1n = tiledp_col[(sn + (j + 1) as usize) * stride];
        s0n = s1n.wrapping_sub(d1c.wrapping_add(d1n).wrapping_add(2) >> 2);
        tmp[i as usize] = s0c;
        tmp[(i + 1) as usize] = d1c.wrapping_add(s0c.wrapping_add(s0n) >> 1);
        i += 2;
        j += 1;
    }

    tmp[i as usize] = s0n;
    if (len & 1) != 0 {
        tmp[(len - 1) as usize] =
            tiledp_col[((len - 1) / 2) as usize * stride].wrapping_sub(d1n.wrapping_add(1) >> 1);
        tmp[(len - 2) as usize] = d1n.wrapping_add(s0n.wrapping_add(tmp[(len - 1) as usize]) >> 1);
    } else {
        tmp[(len - 1) as usize] = d1n.wrapping_add(s0n);
    }

    for i in 0..len as usize {
        tiledp_col[i * stride] = tmp[i];
    }
}

/// Original C function: `opj_idwt3_v_cas1` (openjpeg/src/lib/openjp2/dwt.c:1050).
pub fn opj_idwt3_v_cas1(tmp: &mut [i32], sn: i32, len: i32, tiledp_col: &mut [i32], stride: usize) {
    // in_even = tiledp_col[(sn + k) * stride]; in_odd = tiledp_col[k * stride]
    let sn = sn as usize;
    assert!(len > 2);

    let mut s1 = tiledp_col[(sn + 1) * stride];
    let mut dc =
        tiledp_col[0].wrapping_sub(tiledp_col[sn * stride].wrapping_add(s1).wrapping_add(2) >> 2);
    tmp[0] = tiledp_col[sn * stride].wrapping_add(dc);

    let mut i = 1;
    let mut j = 1;
    while i < len - 2 - if (len & 1) == 0 { 1 } else { 0 } {
        let s2 = tiledp_col[(sn + (j + 1) as usize) * stride];
        let dn =
            tiledp_col[j as usize * stride].wrapping_sub(s1.wrapping_add(s2).wrapping_add(2) >> 2);
        tmp[i as usize] = dc;
        tmp[(i + 1) as usize] = s1.wrapping_add(dn.wrapping_add(dc) >> 1);
        dc = dn;
        s1 = s2;
        i += 2;
        j += 1;
    }
    tmp[i as usize] = dc;
    if (len & 1) == 0 {
        let dn = tiledp_col[(len / 2 - 1) as usize * stride].wrapping_sub(s1.wrapping_add(1) >> 1);
        tmp[(len - 2) as usize] = s1.wrapping_add(dn.wrapping_add(dc) >> 1);
        tmp[(len - 1) as usize] = dn;
    } else {
        tmp[(len - 1) as usize] = s1.wrapping_add(dc);
    }

    for i in 0..len as usize {
        tiledp_col[i * stride] = tmp[i];
    }
}

/// Original C function: `opj_idwt53_v` (openjpeg/src/lib/openjp2/dwt.c:1099).
pub fn opj_idwt53_v(dwt: &mut DwtLocal, tiledp_col: &mut [i32], stride: usize, nb_cols: i32) {
    let sn = dwt.sn;
    let len = sn + dwt.dn;
    let col_span = |c: usize| c..c + (len as usize - 1) * stride + 1;
    if dwt.cas == 0 {
        if len > 1 && nb_cols == PARALLEL_COLS_53 as i32 {
            let tmp = &mut dwt.mem_storage[..PARALLEL_COLS_53 * len as usize];
            opj_idwt53_v_cas0_mcols_simd(tmp, sn, len, tiledp_col, stride);
            return;
        }
        if len > 1 {
            let mem = &mut dwt.mem_storage[..len as usize];
            for c in 0..nb_cols as usize {
                opj_idwt3_v_cas0(mem, sn, len, &mut tiledp_col[col_span(c)], stride);
            }
        }
    } else {
        if len == 1 {
            for c in 0..nb_cols as usize {
                tiledp_col[c] /= 2;
            }
            return;
        }
        if len == 2 {
            let mem = &mut dwt.mem_storage[..len as usize];
            for c in 0..nb_cols as usize {
                let in_even = tiledp_col[c + sn as usize * stride];
                let in_odd = tiledp_col[c];
                mem[1] = in_odd.wrapping_sub(in_even.wrapping_add(1) >> 1);
                mem[0] = in_even.wrapping_add(mem[1]);
                for i in 0..len as usize {
                    tiledp_col[c + i * stride] = mem[i];
                }
            }
            return;
        }
        if len > 2 && nb_cols == PARALLEL_COLS_53 as i32 {
            let tmp = &mut dwt.mem_storage[..PARALLEL_COLS_53 * len as usize];
            opj_idwt53_v_cas1_mcols_simd(tmp, sn, len, tiledp_col, stride);
            return;
        }
        if len > 2 {
            let mem = &mut dwt.mem_storage[..len as usize];
            for c in 0..nb_cols as usize {
                opj_idwt3_v_cas1(mem, sn, len, &mut tiledp_col[col_span(c)], stride);
            }
        }
    }
}

/// Original C function: `opj_dwt_encode_step1` (openjpeg/src/lib/openjp2/dwt.c:1183).
pub fn opj_dwt_encode_step1(w: &mut [f32], mut fw: usize, end: u32, c: f32) {
    for _ in 0..end {
        w[fw] *= c;
        fw += 2;
    }
}

/// Original C function: `opj_dwt_encode_step1_combined` (openjpeg/src/lib/openjp2/dwt.c:1194).
pub fn opj_dwt_encode_step1_combined(
    w: &mut [f32],
    mut fw: usize,
    iters_c1: u32,
    iters_c2: u32,
    c1: f32,
    c2: f32,
) {
    let mut i = 0;
    let iters_common = iters_c1.min(iters_c2);
    assert!((iters_c1 as i32 - iters_c2 as i32).abs() <= 1);
    while i + 3 < iters_common {
        w[fw] *= c1;
        w[fw + 1] *= c2;
        w[fw + 2] *= c1;
        w[fw + 3] *= c2;
        w[fw + 4] *= c1;
        w[fw + 5] *= c2;
        w[fw + 6] *= c1;
        w[fw + 7] *= c2;
        fw += 8;
        i += 4;
    }
    while i < iters_common {
        w[fw] *= c1;
        w[fw + 1] *= c2;
        fw += 2;
        i += 1;
    }
    if i < iters_c1 {
        w[fw] *= c1;
    } else if i < iters_c2 {
        w[fw + 1] *= c2;
    }
}

/// Original C function: `opj_dwt_encode_step2` (openjpeg/src/lib/openjp2/dwt.c:1235).
pub fn opj_dwt_encode_step2(w: &mut [f32], fl: usize, mut fw: usize, end: u32, m: u32, c: f32) {
    let imax = end.min(m);
    if imax > 0 {
        w[fw - 1] += (w[fl] + w[fw]) * c;
        fw += 2;
        let mut i = 1;
        while i + 3 < imax {
            w[fw - 1] += (w[fw - 2] + w[fw]) * c;
            w[fw + 1] += (w[fw] + w[fw + 2]) * c;
            w[fw + 3] += (w[fw + 2] + w[fw + 4]) * c;
            w[fw + 5] += (w[fw + 4] + w[fw + 6]) * c;
            fw += 8;
            i += 4;
        }
        while i < imax {
            w[fw - 1] += (w[fw - 2] + w[fw]) * c;
            fw += 2;
            i += 1;
        }
    }
    if m < end {
        assert!(m + 1 == end);
        w[fw - 1] += (2.0 * w[fw - 2]) * c;
    }
}

/// Original C function: `opj_dwt_encode_1_real` (openjpeg/src/lib/openjp2/dwt.c:1264).
pub fn opj_dwt_encode_1_real(w: &mut [f32], dn: i32, sn: i32, cas: i32) {
    assert!(dn + sn > 1);
    let (a, b) = if cas == 0 {
        (0usize, 1usize)
    } else {
        (1usize, 0usize)
    };
    opj_dwt_encode_step2(
        w,
        a,
        b + 1,
        dn as u32,
        dn.min(sn - b as i32) as u32,
        OPJ_DWT_ALPHA,
    );
    opj_dwt_encode_step2(
        w,
        b,
        a + 1,
        sn as u32,
        sn.min(dn - a as i32) as u32,
        OPJ_DWT_BETA,
    );
    opj_dwt_encode_step2(
        w,
        a,
        b + 1,
        dn as u32,
        dn.min(sn - b as i32) as u32,
        OPJ_DWT_GAMMA,
    );
    opj_dwt_encode_step2(
        w,
        b,
        a + 1,
        sn as u32,
        sn.min(dn - a as i32) as u32,
        OPJ_DWT_DELTA,
    );
    if a == 0 {
        opj_dwt_encode_step1_combined(w, 0, sn as u32, dn as u32, OPJ_INVK, OPJ_K);
    } else {
        opj_dwt_encode_step1_combined(w, 0, dn as u32, sn as u32, OPJ_K, OPJ_INVK);
    }
}

/// Original C function: `opj_dwt_encode_stepsize` (openjpeg/src/lib/openjp2/dwt.c:1315).
pub fn opj_dwt_encode_stepsize(
    stepsize: i32,
    numbps: i32,
    bandno_stepsize: &mut j2k::opj_stepsize,
) {
    let floor_log2 = stepsize.checked_ilog2().unwrap_or(0) as i32;
    let p = floor_log2 - 13;
    let n = 11 - floor_log2;
    bandno_stepsize.mant = (if n < 0 { stepsize >> -n } else { stepsize << n }) & 0x7ff;
    bandno_stepsize.expn = numbps - p;
}

/// Original C function: `opj_dwt_encode_and_deinterleave_h_one_row` (openjpeg/src/lib/openjp2/dwt.c:1332).
///
/// Sample arithmetic wraps (C's signed overflow on full-range input, e.g.
/// 31/32-bit samples after a few levels, wraps in practice; release builds
/// behave identically), so extreme input cannot panic debug builds.
pub fn opj_dwt_encode_and_deinterleave_h_one_row(
    row: &mut [i32],
    tmp: &mut [i32],
    width: u32,
    even: bool,
) {
    if width == 0 {
        // Empty level (a 1-wide tile on an odd origin has one below it). C
        // runs the odd branch and writes `row[0]`, a sample outside the
        // empty row; nothing belongs to this level, so do nothing.
        return;
    }
    let sn = ((width + if even { 1 } else { 0 }) >> 1) as i32;
    let dn = (width - sn as u32) as i32;

    if even {
        if width > 1 {
            let mut i = 0;
            while i < sn - 1 {
                tmp[(sn + i) as usize] = row[(2 * i + 1) as usize].wrapping_sub(
                    row[(2 * i) as usize].wrapping_add(row[(2 * (i + 1)) as usize]) >> 1,
                );
                i += 1;
            }
            if width.is_multiple_of(2) {
                tmp[(sn + i) as usize] =
                    row[(2 * i + 1) as usize].wrapping_sub(row[(2 * i) as usize]);
            }
            row[0] = row[0].wrapping_add(
                tmp[sn as usize]
                    .wrapping_add(tmp[sn as usize])
                    .wrapping_add(2)
                    >> 2,
            );
            i = 1;
            while i < dn {
                row[i as usize] = row[(2 * i) as usize].wrapping_add(
                    tmp[(sn + i - 1) as usize]
                        .wrapping_add(tmp[(sn + i) as usize])
                        .wrapping_add(2)
                        >> 2,
                );
                i += 1;
            }
            if (width % 2) == 1 {
                row[i as usize] = row[(2 * i) as usize].wrapping_add(
                    tmp[(sn + i - 1) as usize]
                        .wrapping_add(tmp[(sn + i - 1) as usize])
                        .wrapping_add(2)
                        >> 2,
                );
            }
            let s = sn as usize;
            row[s..s + dn as usize].copy_from_slice(&tmp[s..s + dn as usize]);
        }
    } else if width == 1 {
        row[0] = row[0].wrapping_mul(2);
    } else {
        let mut i = 1;
        tmp[sn as usize] = row[0].wrapping_sub(row[1]);
        while i < sn {
            tmp[(sn + i) as usize] = row[(2 * i) as usize].wrapping_sub(
                row[(2 * i + 1) as usize].wrapping_add(row[(2 * (i - 1) + 1) as usize]) >> 1,
            );
            i += 1;
        }
        if (width % 2) == 1 {
            tmp[(sn + i) as usize] =
                row[(2 * i) as usize].wrapping_sub(row[(2 * (i - 1) + 1) as usize]);
        }

        i = 0;
        while i < dn - 1 {
            row[i as usize] = row[(2 * i + 1) as usize].wrapping_add(
                tmp[(sn + i) as usize]
                    .wrapping_add(tmp[(sn + i + 1) as usize])
                    .wrapping_add(2)
                    >> 2,
            );
            i += 1;
        }
        if width.is_multiple_of(2) {
            row[i as usize] = row[(2 * i + 1) as usize].wrapping_add(
                tmp[(sn + i) as usize]
                    .wrapping_add(tmp[(sn + i) as usize])
                    .wrapping_add(2)
                    >> 2,
            );
        }
        let s = sn as usize;
        row[s..s + dn as usize].copy_from_slice(&tmp[s..s + dn as usize]);
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_h_one_row_real` (openjpeg/src/lib/openjp2/dwt.c:1386).
pub fn opj_dwt_encode_and_deinterleave_h_one_row_real(
    row_in: &mut [i32],
    tmp_in: &mut [i32],
    width: u32,
    even: bool,
) {
    let sn = ((width + if even { 1 } else { 0 }) >> 1) as i32;
    let dn = (width - sn as u32) as i32;
    // Nothing to transform for 1 sample (C) or an empty level (0 samples:
    // `opj_dwt_encode_1_real` needs at least 2).
    if width <= 1 {
        return;
    }
    let w = width as usize;
    // Bit-copy row -> tmp (f32 copy == i32 copy of the same bits).
    tmp_in[..w].copy_from_slice(&row_in[..w]);
    {
        // Lift on the f32 view; deinterleave below reads it back as i32.
        let tmpf = i32_as_f32_mut(&mut tmp_in[..w]);
        opj_dwt_encode_1_real(tmpf, dn, sn, if even { 0 } else { 1 });
    }
    opj_dwt_deinterleave_h(
        &tmp_in[..w],
        &mut row_in[..w],
        dn,
        sn,
        if even { 0 } else { 1 },
    );
}

/// Original C function: `opj_dwt_encode_h_func` (openjpeg/src/lib/openjp2/dwt.c:1416).
///
/// # Safety
///
/// `payload` must be the `DwtEncodeH` job built by `opj_dwt_encode_procedure`: its raw sample pointer
/// must be valid for reads and writes of every sample in the job's range
/// (the geometry the submitter validated), no other code may access that
/// range until this call returns, and the buffer must outlive the call (the
/// submitter waits for completion through `DwtJobs`).
pub(crate) unsafe fn opj_dwt_encode_h_func(
    payload: thread::ThreadJobPayload,
    _tls: &mut thread::RustTls,
) {
    let thread::ThreadJobPayload::DwtEncodeH(mut job) = payload else {
        panic!("unexpected thread job payload for opj_dwt_encode_h_fun");
    };
    let (rw, w) = (job.rw as usize, job.w as usize);
    let cas0 = job.h.cas == 0;
    let f = job.p_function;
    for j in job.min_j as usize..job.max_j as usize {
        // SAFETY: `opj_dwt_encode_procedure` validated that the sample buffer
        // holds `rh` rows of stride `w >= rw`, and gave each job a disjoint
        // row range `min_j..max_j`, so this row is in bounds and accessed by
        // this job only; the submitter waits for completion before the buffer
        // can be touched again.
        let aj = unsafe { core::slice::from_raw_parts_mut(job.tiledp.add(j * w), rw) };
        f(aj, &mut job.h.mem_storage, rw as u32, cas0);
    }
}

/// Original C function: `opj_dwt_encode_v_func` (openjpeg/src/lib/openjp2/dwt.c:1443).
///
/// # Safety
///
/// `payload` must be the `DwtEncodeV` job built by `opj_dwt_encode_procedure`: its raw sample pointer
/// must be valid for reads and writes of every sample in the job's range
/// (the geometry the submitter validated), no other code may access that
/// range until this call returns, and the buffer must outlive the call (the
/// submitter waits for completion through `DwtJobs`).
pub(crate) unsafe fn opj_dwt_encode_v_func(
    payload: thread::ThreadJobPayload,
    _tls: &mut thread::RustTls,
) {
    let thread::ThreadJobPayload::DwtEncodeV(mut job) = payload else {
        panic!("unexpected thread job payload for opj_dwt_encode_v_fun");
    };
    let (rh, w) = (job.rh, job.w);
    let cas0 = job.v.cas == 0;
    let f = job.p_encode_and_deinterleave_v;
    let mut j = job.min_j;
    while j < job.max_j {
        let cols = (NB_ELTS_V8 as u32).min(job.max_j - j);
        // SAFETY: the buffer holds `rh` rows of stride `w` and `max_j <= rw <=
        // w` (validated by `opj_dwt_encode_procedure`), so columns `j..j + cols`
        // of every row are in bounds; jobs own disjoint column ranges and the
        // submitter waits for completion before touching the buffer again.
        let mut view = unsafe {
            StridedCols::new(
                job.tiledp.add(j as usize),
                w as usize,
                rh as usize,
                cols as usize,
            )
        };
        f(&mut view, &mut job.v.mem_storage, rh, cas0);
        j += cols;
    }
}

/// Original C function: `opj_dwt_fetch_cols_vertical_pass` (openjpeg/src/lib/openjp2/dwt.c:1473).
///
/// Copies the `array.cols` (<= 8) columns of `height` rows into the 8-wide
/// `tmp`, zero-padding unused lanes.
pub fn opj_dwt_fetch_cols_vertical_pass(array: &StridedCols<i32>, tmp: &mut [i32], height: u32) {
    let cols = array.cols;
    if cols == NB_ELTS_V8 {
        for k in 0..height as usize {
            tmp[NB_ELTS_V8 * k..NB_ELTS_V8 * k + NB_ELTS_V8].copy_from_slice(array.row(k));
        }
    } else {
        for k in 0..height as usize {
            let t = &mut tmp[NB_ELTS_V8 * k..NB_ELTS_V8 * k + NB_ELTS_V8];
            t[..cols].copy_from_slice(array.row(k));
            t[cols..].fill(0);
        }
    }
}

/// Original C function: `opj_dwt_deinterleave_v_cols` (openjpeg/src/lib/openjp2/dwt.c:1505).
pub fn opj_dwt_deinterleave_v_cols(
    src: &[i32],
    dst: &mut StridedCols<i32>,
    dn: i32,
    sn: i32,
    cas: i32,
) {
    let cols = dst.cols;
    let mut i = sn;
    let mut dest = 0usize;
    let mut s = cas as usize * NB_ELTS_V8;

    for _ in 0..2 {
        while i > 0 {
            if cols == NB_ELTS_V8 {
                // Fixed-size copy: a variable-length one is a `memmove` call.
                let row: &mut [i32; NB_ELTS_V8] = dst.row_mut(dest).try_into().unwrap();
                *row = src[s..s + NB_ELTS_V8].try_into().unwrap();
            } else {
                dst.row_mut(dest).copy_from_slice(&src[s..s + cols]);
            }
            dest += 1;
            s += 2 * NB_ELTS_V8;
            i -= 1;
        }
        dest = sn as usize;
        s = (1 - cas) as usize * NB_ELTS_V8;
        i = dn;
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_v` (openjpeg/src/lib/openjp2/dwt.c:1563).
///
/// Sample arithmetic wraps, as in `opj_dwt_encode_and_deinterleave_h_one_row`.
pub fn opj_dwt_encode_and_deinterleave_v(
    array: &mut StridedCols<i32>,
    tmp: &mut [i32],
    height: u32,
    even: bool,
) {
    const N: usize = NB_ELTS_V8;
    if height == 0 {
        // Empty level: C only scribbles on the scratch (and deinterleaves
        // nothing back); the scratch may be shorter than two rows here.
        return;
    }
    let sn = (height + if even { 1 } else { 0 }) >> 1;
    let dn = height - sn;
    let tmp_len = height as usize * N;
    // `a + b` and `(a + b + 2)`, wrapping.
    let add = |a: i32, b: i32| a.wrapping_add(b);
    let add2 = |a: i32, b: i32| a.wrapping_add(b).wrapping_add(2);

    opj_dwt_fetch_cols_vertical_pass(array, &mut tmp[..tmp_len], height);

    if even {
        if height > 1 {
            let mut i = 0;
            while i + 1 < sn {
                for c in 0..N {
                    let d = ((1 + i * 2) as usize) * N + c;
                    let rhs = add(
                        tmp[(i as usize * 2) * N + c],
                        tmp[(((i + 1) * 2) as usize) * N + c],
                    ) >> 1;
                    tmp[d] = tmp[d].wrapping_sub(rhs);
                }
                i += 1;
            }
            if height.is_multiple_of(2) {
                for c in 0..N {
                    let d = ((1 + i * 2) as usize) * N + c;
                    let rhs = tmp[(i as usize * 2) * N + c];
                    tmp[d] = tmp[d].wrapping_sub(rhs);
                }
            }
            for c in 0..N {
                let rhs = add2(tmp[N + c], tmp[N + c]) >> 2;
                tmp[c] = tmp[c].wrapping_add(rhs);
            }
            i = 1;
            while i < dn {
                for c in 0..N {
                    let s = (i as usize * 2) * N + c;
                    let rhs = add2(
                        tmp[((1 + (i - 1) * 2) as usize) * N + c],
                        tmp[((1 + i * 2) as usize) * N + c],
                    ) >> 2;
                    tmp[s] = tmp[s].wrapping_add(rhs);
                }
                i += 1;
            }
            if (height % 2) == 1 {
                for c in 0..N {
                    let s = (i as usize * 2) * N + c;
                    let rhs = add2(
                        tmp[((1 + (i - 1) * 2) as usize) * N + c],
                        tmp[((1 + (i - 1) * 2) as usize) * N + c],
                    ) >> 2;
                    tmp[s] = tmp[s].wrapping_add(rhs);
                }
            }
        }
    } else if height == 1 {
        for c in 0..N {
            tmp[c] = tmp[c].wrapping_mul(2);
        }
    } else {
        for c in 0..N {
            let rhs = tmp[N + c];
            tmp[c] = tmp[c].wrapping_sub(rhs);
        }
        let mut i = 1;
        while i < sn {
            for c in 0..N {
                let s = (i as usize * 2) * N + c;
                let rhs = add(
                    tmp[((1 + i * 2) as usize) * N + c],
                    tmp[((1 + (i - 1) * 2) as usize) * N + c],
                ) >> 1;
                tmp[s] = tmp[s].wrapping_sub(rhs);
            }
            i += 1;
        }
        if (height % 2) == 1 {
            for c in 0..N {
                let s = (i as usize * 2) * N + c;
                let rhs = tmp[((1 + (i - 1) * 2) as usize) * N + c];
                tmp[s] = tmp[s].wrapping_sub(rhs);
            }
        }
        i = 0;
        while i + 1 < dn {
            for c in 0..N {
                let d = ((1 + i * 2) as usize) * N + c;
                let rhs = add2(
                    tmp[(i as usize * 2) * N + c],
                    tmp[(((i + 1) * 2) as usize) * N + c],
                ) >> 2;
                tmp[d] = tmp[d].wrapping_add(rhs);
            }
            i += 1;
        }
        if height.is_multiple_of(2) {
            for c in 0..N {
                let d = ((1 + i * 2) as usize) * N + c;
                let rhs = add2(tmp[(i as usize * 2) * N + c], tmp[(i as usize * 2) * N + c]) >> 2;
                tmp[d] = tmp[d].wrapping_add(rhs);
            }
        }
    }

    opj_dwt_deinterleave_v_cols(
        &tmp[..tmp_len],
        array,
        dn as i32,
        sn as i32,
        if even { 0 } else { 1 },
    );
}

/// Original C function: `opj_v8dwt_encode_step1` (openjpeg/src/lib/openjp2/dwt.c:1793).
pub fn opj_v8dwt_encode_step1(w: &mut [f32], fw: usize, end: u32, cst: f32) {
    for i in 0..end {
        for c in 0..NB_ELTS_V8 {
            w[fw + i as usize * 2 * NB_ELTS_V8 + c] *= cst;
        }
    }
}

/// Original C function: `opj_v8dwt_encode_step2` (openjpeg/src/lib/openjp2/dwt.c:1816).
pub fn opj_v8dwt_encode_step2(w: &mut [f32], fl: usize, mut fw: usize, end: u32, m: u32, cst: f32) {
    const N: usize = NB_ELTS_V8;
    let imax = end.min(m);
    if imax > 0 {
        for c in 0..N {
            w[fw - N + c] += (w[fl + c] + w[fw + c]) * cst;
        }
        fw += 2 * N;
        let mut i = 1;
        while i < imax {
            for c in 0..N {
                w[fw - N + c] += (w[fw - 2 * N + c] + w[fw + c]) * cst;
            }
            fw += 2 * N;
            i += 1;
        }
    }
    if m < end {
        assert!(m + 1 == end);
        for c in 0..N {
            w[fw - N + c] += (2.0 * w[fw - 2 * N + c]) * cst;
        }
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_v_real` (openjpeg/src/lib/openjp2/dwt.c:1873).
pub fn opj_dwt_encode_and_deinterleave_v_real(
    array_in: &mut StridedCols<i32>,
    tmp_in: &mut [i32],
    height: u32,
    even: bool,
) {
    let sn = ((height + if even { 1 } else { 0 }) >> 1) as i32;
    let dn = (height - sn as u32) as i32;
    // As for the rows: 1 sample is the identity, 0 an empty level.
    if height <= 1 {
        return;
    }
    let tmp_len = height as usize * NB_ELTS_V8;

    opj_dwt_fetch_cols_vertical_pass(array_in, &mut tmp_in[..tmp_len], height);

    {
        let (a, b) = if even {
            (0usize, 1usize)
        } else {
            (1usize, 0usize)
        };
        // Lift on the f32 view; the deinterleave below reads it back as i32.
        let tmpw = i32_as_f32_mut(&mut tmp_in[..tmp_len]);
        opj_v8dwt_encode_step2(
            tmpw,
            a * NB_ELTS_V8,
            (b + 1) * NB_ELTS_V8,
            dn as u32,
            dn.min(sn - b as i32) as u32,
            OPJ_DWT_ALPHA,
        );
        opj_v8dwt_encode_step2(
            tmpw,
            b * NB_ELTS_V8,
            (a + 1) * NB_ELTS_V8,
            sn as u32,
            sn.min(dn - a as i32) as u32,
            OPJ_DWT_BETA,
        );
        opj_v8dwt_encode_step2(
            tmpw,
            a * NB_ELTS_V8,
            (b + 1) * NB_ELTS_V8,
            dn as u32,
            dn.min(sn - b as i32) as u32,
            OPJ_DWT_GAMMA,
        );
        opj_v8dwt_encode_step2(
            tmpw,
            b * NB_ELTS_V8,
            (a + 1) * NB_ELTS_V8,
            sn as u32,
            sn.min(dn - a as i32) as u32,
            OPJ_DWT_DELTA,
        );
        opj_v8dwt_encode_step1(tmpw, b * NB_ELTS_V8, dn as u32, OPJ_K);
        opj_v8dwt_encode_step1(tmpw, a * NB_ELTS_V8, sn as u32, OPJ_INVK);
    }

    opj_dwt_deinterleave_v_cols(
        &tmp_in[..tmp_len],
        array_in,
        dn,
        sn,
        if even { 0 } else { 1 },
    );
}

/// Original C function: `opj_dwt_encode_procedure` (openjpeg/src/lib/openjp2/dwt.c:1943).
pub fn opj_dwt_encode_procedure(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    p_encode_and_deinterleave_v: opj_encode_and_deinterleave_v_fnptr_type,
    p_encode_and_deinterleave_h_one_row: opj_encode_and_deinterleave_h_one_row_fnptr_type,
) -> Result<(), DwtError> {
    if tilec.x1 < tilec.x0 {
        return Err(DwtError::InvalidGeometry);
    }
    let w = (tilec.x1 - tilec.x0) as u32;
    let numres = tilec.numresolutions;
    let resolutions = decoded_resolutions(tilec, numres)?;
    if numres == 1 {
        return Ok(());
    }
    let extent = check_levels(resolutions, Some(w))?;
    if extent == 0 {
        // Every level is empty (e.g. an empty tile component, whose sample
        // buffer tcd leaves null): no sample is touched.
        return Ok(());
    }
    let data_len = tile_data_len(tilec)?;
    if extent > data_len {
        return Err(DwtError::InvalidGeometry);
    }
    let resolutions = level_geometry(resolutions);
    let num_threads = thread::opj_thread_pool_get_thread_count(tp.map(|tp| unsafe { tp.as_ref() }));
    let tiledp = tilec.data;

    let l_data_size = (opj_dwt_max_resolution(&resolutions) as usize)
        .checked_mul(NB_ELTS_V8)
        .ok_or(DwtError::BufferSizeOverflow)?;
    let mut bj_storage = vec![0; l_data_size];

    for l in (1..numres as usize).rev() {
        let cur = &resolutions[l];
        let last = &resolutions[l - 1];
        let rw = (cur.x1 - cur.x0) as u32;
        let rh = (cur.y1 - cur.y0) as u32;
        let rw1 = (last.x1 - last.x0) as u32;
        let rh1 = (last.y1 - last.y0) as u32;
        let cas_row = (cur.x0 & 1) as i32;
        let cas_col = (cur.y0 & 1) as i32;

        let mut sn = rh1 as i32;
        let mut dn = (rh - rh1) as i32;
        if num_threads <= 1 || rw < 2 * NB_ELTS_V8 as u32 {
            let mut j = 0;
            while j < rw {
                let cols = (NB_ELTS_V8 as u32).min(rw - j);
                // SAFETY: `check_levels` + the `extent <= data_len` check above
                // guarantee the buffer covers `rh` rows of stride `w >= rw`, so
                // columns `j..j + cols` of every row are in bounds. No job is in
                // flight on this buffer.
                let mut view = unsafe {
                    StridedCols::new(
                        tiledp.add(j as usize),
                        w as usize,
                        rh as usize,
                        cols as usize,
                    )
                };
                p_encode_and_deinterleave_v(&mut view, &mut bj_storage, rh, cas_col == 0);
                j += cols;
            }
        } else {
            let mut num_jobs = num_threads as u32;
            if rw < num_jobs {
                num_jobs = rw;
            }
            let step_j = ((rw / num_jobs) / NB_ELTS_V8 as u32) * NB_ELTS_V8 as u32;
            // Declared after everything the jobs borrow: waits on unwind too.
            let jobs = DwtJobs::new(tp);
            let mut submit_failed = false;
            for j in 0..num_jobs {
                let max_j = if j + 1 == num_jobs {
                    rw
                } else {
                    (j + 1) * step_j
                };
                let job = Box::new(DwtEncodeVJob {
                    v: DwtLocal {
                        mem_storage: vec![0; l_data_size],
                        dn,
                        sn,
                        cas: cas_col,
                    },
                    rh,
                    w,
                    tiledp,
                    min_j: j * step_j,
                    max_j,
                    p_encode_and_deinterleave_v,
                });
                if thread::opj_thread_pool_submit_job(
                    tp.map(|mut tp| unsafe { tp.as_mut() }),
                    opj_dwt_encode_v_func,
                    thread::ThreadJobPayload::DwtEncodeV(job),
                )
                .is_err()
                {
                    submit_failed = true;
                    break;
                }
            }
            // Always wait: queued jobs hold pointers into the sample buffer.
            let finished = jobs.finish();
            if submit_failed {
                return Err(DwtError::ThreadPool);
            }
            finished?;
        }

        sn = rw1 as i32;
        dn = (rw - rw1) as i32;
        if num_threads <= 1 || rh <= 1 {
            // SAFETY: as above.
            let data = unsafe { core::slice::from_raw_parts_mut(tiledp, data_len) };
            for j in 0..rh as usize {
                let aj = &mut data[j * w as usize..j * w as usize + rw as usize];
                p_encode_and_deinterleave_h_one_row(aj, &mut bj_storage, rw, cas_row == 0);
            }
        } else {
            let mut num_jobs = num_threads as u32;
            if rh < num_jobs {
                num_jobs = rh;
            }
            let step_j = rh / num_jobs;
            // Declared after everything the jobs borrow: waits on unwind too.
            let jobs = DwtJobs::new(tp);
            let mut submit_failed = false;
            for j in 0..num_jobs {
                let mut max_j = (j + 1) * step_j;
                if j == num_jobs - 1 {
                    max_j = rh;
                }
                let job = Box::new(DwtEncodeHJob {
                    h: DwtLocal {
                        mem_storage: vec![0; l_data_size],
                        dn,
                        sn,
                        cas: cas_row,
                    },
                    rw,
                    w,
                    tiledp,
                    min_j: j * step_j,
                    max_j,
                    p_function: p_encode_and_deinterleave_h_one_row,
                });
                if thread::opj_thread_pool_submit_job(
                    tp.map(|mut tp| unsafe { tp.as_mut() }),
                    opj_dwt_encode_h_func,
                    thread::ThreadJobPayload::DwtEncodeH(job),
                )
                .is_err()
                {
                    submit_failed = true;
                    break;
                }
            }
            // Always wait: queued jobs hold pointers into the sample buffer.
            let finished = jobs.finish();
            if submit_failed {
                return Err(DwtError::ThreadPool);
            }
            finished?;
        }
    }

    Ok(())
}

/// Original C function: `opj_dwt_encode` (openjpeg/src/lib/openjp2/dwt.c:2125).
pub fn opj_dwt_encode(
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
) -> Result<(), DwtError> {
    opj_dwt_encode_procedure(
        thread_pool,
        tilec,
        opj_dwt_encode_and_deinterleave_v,
        opj_dwt_encode_and_deinterleave_h_one_row,
    )
}

/// Original C function: `opj_dwt_decode` (openjpeg/src/lib/openjp2/dwt.c:2136).
pub fn opj_dwt_decode(
    whole_tile_decoding: bool,
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    if whole_tile_decoding {
        opj_dwt_decode_tile(thread_pool, tilec, numres)
    } else {
        opj_dwt_decode_partial_tile(tilec, numres)
    }
}

/// Original C function: `opj_dwt_getnorm` (openjpeg/src/lib/openjp2/dwt.c:2149).
pub fn opj_dwt_getnorm(mut level: u32, orient: u32) -> f64 {
    assert!(orient < 4);
    if orient == 0 && level >= 10 {
        level = 9;
    } else if orient > 0 && level >= 9 {
        level = 8;
    }
    OPJ_DWT_NORMS[orient as usize][level as usize]
}

/// Original C function: `opj_dwt_encode_real` (openjpeg/src/lib/openjp2/dwt.c:2165).
pub fn opj_dwt_encode_real(
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
) -> Result<(), DwtError> {
    opj_dwt_encode_procedure(
        thread_pool,
        tilec,
        opj_dwt_encode_and_deinterleave_v_real,
        opj_dwt_encode_and_deinterleave_h_one_row_real,
    )
}

/// Original C function: `opj_dwt_getnorm_real` (openjpeg/src/lib/openjp2/dwt.c:2176).
pub fn opj_dwt_getnorm_real(mut level: u32, orient: u32) -> f64 {
    assert!(orient < 4);
    if orient == 0 && level >= 10 {
        level = 9;
    } else if orient > 0 && level >= 9 {
        level = 8;
    }
    OPJ_DWT_NORMS_REAL[orient as usize][level as usize]
}

/// Original C function: `opj_dwt_calc_explicit_stepsizes` (openjpeg/src/lib/openjp2/dwt.c:2189).
pub fn opj_dwt_calc_explicit_stepsizes(tccp: &mut j2k::opj_tccp, prec: u32) {
    // numresolutions == 0 would underflow (and request a ~4G-entry table).
    let Some(numbands) = tccp
        .numresolutions
        .checked_mul(3)
        .and_then(|n| n.checked_sub(2))
    else {
        return;
    };
    tccp.stepsizes_storage
        .resize(numbands as usize, j2k::opj_stepsize::default());
    tccp.stepsizes = tccp.stepsizes_storage.as_mut_ptr();
    let mut bandno = 0;
    while bandno < numbands {
        let resno = if bandno == 0 {
            0
        } else {
            ((bandno - 1) / 3) + 1
        };
        let orient = if bandno == 0 {
            0
        } else {
            ((bandno - 1) % 3) + 1
        };
        let level = tccp.numresolutions - 1 - resno;
        let gain = if tccp.qmfbid == 0 {
            0
        } else if orient == 0 {
            0
        } else if orient == 1 || orient == 2 {
            1
        } else {
            2
        };
        let stepsize = if tccp.qntsty == 0 {
            1.0
        } else {
            let norm = opj_dwt_getnorm_real(level, orient);
            ((1u32 << gain) as f64) / norm
        };
        opj_dwt_encode_stepsize(
            (stepsize * 8192.0).floor() as i32,
            (prec + gain) as i32,
            &mut tccp.stepsizes_storage[bandno as usize],
        );
        bandno += 1;
    }
}

/// Original C function: `opj_dwt_max_resolution` (openjpeg/src/lib/openjp2/dwt.c:2216).
pub fn opj_dwt_max_resolution(resolutions: &[tcd::opj_tcd_resolution]) -> u32 {
    resolutions
        .iter()
        .skip(1)
        .map(|resolution| {
            let w = (resolution.x1 - resolution.x0) as u32;
            let h = (resolution.y1 - resolution.y0) as u32;
            w.max(h)
        })
        .max()
        .unwrap_or(0)
}

/// Original C function: `opj_dwt_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c:2242).
///
/// # Safety
///
/// `payload` must be the `DwtDecodeH` job built by `opj_dwt_decode_tile`: its raw sample pointer
/// must be valid for reads and writes of every sample in the job's range
/// (the geometry the submitter validated), no other code may access that
/// range until this call returns, and the buffer must outlive the call (the
/// submitter waits for completion through `DwtJobs`).
pub(crate) unsafe fn opj_dwt_decode_h_func(
    payload: thread::ThreadJobPayload,
    _tls: &mut thread::RustTls,
) {
    let thread::ThreadJobPayload::DwtDecodeH(mut job) = payload else {
        panic!("unexpected thread job payload for opj_dwt_decode_h_fun");
    };
    let (w, rw) = (job.w as usize, job.rw as usize);
    let (min_j, max_j) = (job.min_j as usize, job.max_j as usize);
    if min_j >= max_j {
        return;
    }
    // SAFETY: `opj_dwt_decode_tile` validated that the sample buffer holds `rh`
    // rows of stride `w >= rw` (`(rh - 1) * w + rw` samples) and gave each job a
    // disjoint row range `min_j..max_j` (`max_j <= rh`), so this slice is in
    // bounds and no other job touches it; the submitter waits for completion
    // before reusing the buffer.
    let rows = unsafe {
        core::slice::from_raw_parts_mut(job.tiledp.add(min_j * w), (max_j - min_j - 1) * w + rw)
    };
    for j in 0..max_j - min_j {
        opj_idwt53_h(&mut job.h, &mut rows[j * w..j * w + rw]);
    }
}

/// Original C function: `opj_dwt_decode_v_func` (openjpeg/src/lib/openjp2/dwt.c:2266).
///
/// # Safety
///
/// `payload` must be the `DwtDecodeV` job built by `opj_dwt_decode_tile`: its raw sample pointer
/// must be valid for reads and writes of every sample in the job's range
/// (the geometry the submitter validated), no other code may access that
/// range until this call returns, and the buffer must outlive the call (the
/// submitter waits for completion through `DwtJobs`).
pub(crate) unsafe fn opj_dwt_decode_v_func(
    payload: thread::ThreadJobPayload,
    _tls: &mut thread::RustTls,
) {
    let thread::ThreadJobPayload::DwtDecodeV(mut job) = payload else {
        panic!("unexpected thread job payload for opj_dwt_decode_v_fun");
    };
    let w = job.w as usize;
    let len = (job.v.sn + job.v.dn) as usize;
    let (min_j, max_j) = (job.min_j as usize, job.max_j as usize);
    if len == 0 || min_j >= max_j {
        return;
    }
    // Job-local copy of one group of columns (see `StridedCols`).
    let mut blk = vec![0i32; len * PARALLEL_COLS_53];
    let mut j = min_j;
    while j < max_j {
        let nb = PARALLEL_COLS_53.min(max_j - j);
        #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
        if nb == PARALLEL_COLS_53 {
            // SAFETY: as for the view below: rows `0..len` of columns
            // `j..j + 8` are in bounds and owned by this job.
            if unsafe { idwt53_v_mcols_raw(&mut job.v, job.tiledp.add(j), w) } {
                j += nb;
                continue;
            }
        }
        // SAFETY: the buffer holds `len` rows of stride `w`, and `max_j <= rw
        // <= w` (validated by `opj_dwt_decode_tile`), so columns `j..j + nb` of
        // every row are in bounds; jobs own disjoint column ranges and the
        // submitter waits for completion before touching the buffer again.
        let mut view = unsafe { StridedCols::new(job.tiledp.add(j), w, len, nb) };
        let blk = &mut blk[..len * nb];
        view.gather(blk);
        opj_idwt53_v(&mut job.v, blk, nb, nb as i32);
        view.scatter(blk);
        j += nb;
    }
}

/// Original C function: `opj_dwt_decode_tile` (openjpeg/src/lib/openjp2/dwt.c:2290).
pub fn opj_dwt_decode_tile(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    let resolutions = decoded_resolutions(tilec, numres)?;
    let min_res = tilec.minimum_num_resolutions as usize;
    let stride_res = min_res
        .checked_sub(1)
        .and_then(|i| tilec.resolutions_storage.get(i))
        .ok_or(DwtError::InvalidGeometry)?;
    let w = res_dims(stride_res)?.0;

    if numres == 1 || w == 0 {
        return Ok(());
    }
    let extent = check_levels(resolutions, Some(w))?;
    if extent == 0 {
        // Every level is empty (e.g. an empty tile component, whose sample
        // buffer tcd leaves null): no sample is touched.
        return Ok(());
    }
    let data_len = tile_data_len(tilec)?;
    if extent > data_len {
        return Err(DwtError::InvalidGeometry);
    }
    let resolutions = level_geometry(resolutions);
    let tiledp = tilec.data;
    let w_us = w as usize;

    let num_threads = thread::opj_thread_pool_get_thread_count(tp.map(|tp| unsafe { tp.as_ref() }));
    let h_mem_size = (opj_dwt_max_resolution(&resolutions) as usize)
        .checked_mul(PARALLEL_COLS_53)
        .ok_or(DwtError::BufferSizeOverflow)?;
    let mut h = DwtLocal {
        mem_storage: vec![0; h_mem_size],
        ..DwtLocal::default()
    };
    let mut v = DwtLocal::default();

    let (mut rw, mut rh) = res_dims(&resolutions[0])?;
    for tr in &resolutions[1..] {
        h.sn = rw as i32;
        v.sn = rh as i32;
        rw = (tr.x1 - tr.x0) as u32;
        rh = (tr.y1 - tr.y0) as u32;
        h.dn = (rw - h.sn as u32) as i32;
        h.cas = (tr.x0 & 1) as i32;

        if num_threads <= 1 || rh <= 1 {
            // SAFETY: `check_levels` + `extent <= data_len` guarantee the buffer
            // covers `rh` rows of stride `w >= rw`; no job is in flight.
            let data = unsafe { core::slice::from_raw_parts_mut(tiledp, data_len) };
            for j in 0..rh as usize {
                opj_idwt53_h(&mut h, &mut data[j * w_us..j * w_us + rw as usize]);
            }
        } else {
            let mut num_jobs = num_threads as u32;
            if rh < num_jobs {
                num_jobs = rh;
            }
            let step_j = rh / num_jobs;
            // Declared after everything the jobs borrow: waits on unwind too.
            let jobs = DwtJobs::new(tp);
            let mut submit_failed = false;
            for j in 0..num_jobs {
                let mut max_j = (j + 1) * step_j;
                if j == num_jobs - 1 {
                    max_j = rh;
                }
                let job = Box::new(DwtDecodeHJob {
                    h: DwtLocal {
                        mem_storage: vec![0; h_mem_size],
                        dn: h.dn,
                        sn: h.sn,
                        cas: h.cas,
                    },
                    rw,
                    w,
                    tiledp,
                    min_j: j * step_j,
                    max_j,
                });
                if thread::opj_thread_pool_submit_job(
                    tp.map(|mut tp| unsafe { tp.as_mut() }),
                    opj_dwt_decode_h_func,
                    thread::ThreadJobPayload::DwtDecodeH(job),
                )
                .is_err()
                {
                    submit_failed = true;
                    break;
                }
            }
            // Always wait: queued jobs hold pointers into the sample buffer.
            let finished = jobs.finish();
            if submit_failed {
                return Err(DwtError::ThreadPool);
            }
            finished?;
        }

        v.dn = (rh - v.sn as u32) as i32;
        v.cas = (tr.y0 & 1) as i32;
        if num_threads <= 1 || rw <= 1 {
            // C shares one scratch between both passes (`v.mem = h.mem`).
            core::mem::swap(&mut h.mem_storage, &mut v.mem_storage);
            let len = (v.sn + v.dn) as usize;
            if len > 0 {
                // SAFETY: as above (`(len - 1) * w + rw <= extent <= data_len`).
                let data = unsafe { core::slice::from_raw_parts_mut(tiledp, data_len) };
                let tiledp_v = &mut data[..(len - 1) * w_us + rw as usize];
                let mut j = 0usize;
                while j + PARALLEL_COLS_53 <= rw as usize {
                    opj_idwt53_v(&mut v, &mut tiledp_v[j..], w_us, PARALLEL_COLS_53 as i32);
                    j += PARALLEL_COLS_53;
                }
                if j < rw as usize {
                    opj_idwt53_v(&mut v, &mut tiledp_v[j..], w_us, (rw as usize - j) as i32);
                }
            }
            core::mem::swap(&mut h.mem_storage, &mut v.mem_storage);
        } else {
            let mut num_jobs = num_threads as u32;
            if rw < num_jobs {
                num_jobs = rw;
            }
            let step_j = rw / num_jobs;
            // Declared after everything the jobs borrow: waits on unwind too.
            let jobs = DwtJobs::new(tp);
            let mut submit_failed = false;
            for j in 0..num_jobs {
                let mut max_j = (j + 1) * step_j;
                if j == num_jobs - 1 {
                    max_j = rw;
                }
                let job = Box::new(DwtDecodeVJob {
                    v: DwtLocal {
                        mem_storage: vec![0; h_mem_size],
                        dn: v.dn,
                        sn: v.sn,
                        cas: v.cas,
                    },
                    rh,
                    w,
                    tiledp,
                    min_j: j * step_j,
                    max_j,
                });
                if thread::opj_thread_pool_submit_job(
                    tp.map(|mut tp| unsafe { tp.as_mut() }),
                    opj_dwt_decode_v_func,
                    thread::ThreadJobPayload::DwtDecodeV(job),
                )
                .is_err()
                {
                    submit_failed = true;
                    break;
                }
            }
            // Always wait: queued jobs hold pointers into the sample buffer.
            let finished = jobs.finish();
            if submit_failed {
                return Err(DwtError::ThreadPool);
            }
            finished?;
        }
    }
    Ok(())
}

/// Original C function: `opj_dwt_interleave_partial_h` (openjpeg/src/lib/openjp2/dwt.c:2454).
///
/// An empty window (`x1 <= x0`) reads nothing, as the forgiving C sparse-array
/// read does. Errors if `dest` is too small for the window.
pub fn opj_dwt_interleave_partial_h(
    dest: &mut [i32],
    cas: i32,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_line: u32,
    sn: u32,
    win_l_x0: u32,
    win_l_x1: u32,
    win_h_x0: u32,
    win_h_x1: u32,
) -> Result<(), DwtError> {
    let cas = cas as usize;
    if win_l_x1 > win_l_x0 {
        let len = (win_l_x1 - win_l_x0 - 1) as usize * 2 + 1;
        let off = cas + 2 * win_l_x0 as usize;
        let dest_l = dest
            .get_mut(off..off + len)
            .ok_or(DwtError::InvalidGeometry)?;
        sa.read(win_l_x0, sa_line, win_l_x1, sa_line + 1, dest_l, 2, 0, true)
            .map_err(|_| DwtError::SparseArray)?;
    }
    if win_h_x1 > win_h_x0 {
        let len = (win_h_x1 - win_h_x0 - 1) as usize * 2 + 1;
        let off = (1 - cas) + 2 * win_h_x0 as usize;
        let dest_h = dest
            .get_mut(off..off + len)
            .ok_or(DwtError::InvalidGeometry)?;
        sa.read(
            sn.saturating_add(win_h_x0),
            sa_line,
            sn.saturating_add(win_h_x1),
            sa_line + 1,
            dest_h,
            2,
            0,
            true,
        )
        .map_err(|_| DwtError::SparseArray)?;
    }
    Ok(())
}

/// Original C function: `opj_dwt_interleave_partial_v` (openjpeg/src/lib/openjp2/dwt.c:2481).
///
/// An empty window reads nothing, as the forgiving C sparse-array read does.
pub fn opj_dwt_interleave_partial_v(
    dest: &mut [i32],
    cas: i32,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_col: u32,
    nb_cols: u32,
    sn: u32,
    win_l_y0: u32,
    win_l_y1: u32,
    win_h_y0: u32,
    win_h_y1: u32,
) -> Result<(), DwtError> {
    let cas = cas as usize;
    if nb_cols == 0 {
        return Ok(());
    }
    if win_l_y1 > win_l_y0 {
        let len = (win_l_y1 - win_l_y0 - 1) as usize * 8 + nb_cols as usize;
        let off = cas * 4 + 2 * 4 * win_l_y0 as usize;
        let dest_l = dest
            .get_mut(off..off + len)
            .ok_or(DwtError::InvalidGeometry)?;
        sa.read(
            sa_col,
            win_l_y0,
            sa_col + nb_cols,
            win_l_y1,
            dest_l,
            1,
            2 * 4,
            true,
        )
        .map_err(|_| DwtError::SparseArray)?;
    }
    if win_h_y1 > win_h_y0 {
        let len = (win_h_y1 - win_h_y0 - 1) as usize * 8 + nb_cols as usize;
        let off = (1 - cas) * 4 + 2 * 4 * win_h_y0 as usize;
        let dest_h = dest
            .get_mut(off..off + len)
            .ok_or(DwtError::InvalidGeometry)?;
        sa.read(
            sa_col,
            sn.saturating_add(win_h_y0),
            sa_col + nb_cols,
            sn.saturating_add(win_h_y1),
            dest_h,
            1,
            2 * 4,
            true,
        )
        .map_err(|_| DwtError::SparseArray)?;
    }
    Ok(())
}

/// Original C function: `opj_dwt_decode_partial_1` (openjpeg/src/lib/openjp2/dwt.c:2508).
pub fn opj_dwt_decode_partial_1(
    a: &mut [i32],
    dn: i32,
    sn: i32,
    cas: i32,
    win_l_x0: i32,
    win_l_x1: i32,
    win_h_x0: i32,
    win_h_x1: i32,
) {
    {
        macro_rules! s {
            ($i:expr) => {
                a[($i as usize) * 2]
            };
        }
        macro_rules! d {
            ($i:expr) => {
                a[1 + ($i as usize) * 2]
            };
        }
        macro_rules! s_ {
            ($i:expr) => {
                if $i < 0 {
                    a[0]
                } else if $i >= sn {
                    a[((sn - 1) as usize) * 2]
                } else {
                    a[($i as usize) * 2]
                }
            };
        }
        macro_rules! d_ {
            ($i:expr) => {
                if $i < 0 {
                    a[1]
                } else if $i >= dn {
                    a[1 + ((dn - 1) as usize) * 2]
                } else {
                    a[1 + ($i as usize) * 2]
                }
            };
        }
        macro_rules! ss_ {
            ($i:expr) => {
                if $i < 0 {
                    a[0]
                } else if $i >= dn {
                    a[((dn - 1) as usize) * 2]
                } else {
                    a[($i as usize) * 2]
                }
            };
        }
        macro_rules! dd_ {
            ($i:expr) => {
                if $i < 0 {
                    a[1]
                } else if $i >= sn {
                    a[1 + ((sn - 1) as usize) * 2]
                } else {
                    a[1 + ($i as usize) * 2]
                }
            };
        }

        if cas == 0 {
            if dn > 0 || sn > 1 {
                let mut i = win_l_x0;
                if i < win_l_x1 {
                    s!(i) =
                        s!(i).wrapping_sub(d_!(i - 1).wrapping_add(d_!(i)).wrapping_add(2) >> 2);
                    i += 1;
                    let mut i_max = win_l_x1;
                    if i_max > dn {
                        i_max = dn;
                    }
                    while i < i_max {
                        s!(i) =
                            s!(i).wrapping_sub(d!(i - 1).wrapping_add(d!(i)).wrapping_add(2) >> 2);
                        i += 1;
                    }
                    while i < win_l_x1 {
                        s!(i) = s!(i)
                            .wrapping_sub(d_!(i - 1).wrapping_add(d_!(i)).wrapping_add(2) >> 2);
                        i += 1;
                    }
                }

                i = win_h_x0;
                if i < win_h_x1 {
                    let mut i_max = win_h_x1;
                    if i_max >= sn {
                        i_max = sn - 1;
                    }
                    while i < i_max {
                        d!(i) = d!(i).wrapping_add(s!(i).wrapping_add(s!(i + 1)) >> 1);
                        i += 1;
                    }
                    while i < win_h_x1 {
                        d!(i) = d!(i).wrapping_add(s_!(i).wrapping_add(s_!(i + 1)) >> 1);
                        i += 1;
                    }
                }
            }
        } else if sn == 0 && dn == 1 {
            s!(0) /= 2;
        } else {
            let mut i = win_l_x0;
            while i < win_l_x1 {
                d!(i) = d!(i).wrapping_sub(ss_!(i).wrapping_add(ss_!(i + 1)).wrapping_add(2) >> 2);
                i += 1;
            }
            i = win_h_x0;
            while i < win_h_x1 {
                s!(i) = s!(i).wrapping_add(dd_!(i).wrapping_add(dd_!(i - 1)) >> 1);
                i += 1;
            }
        }
    }
}

/// Original C function: `opj_dwt_decode_partial_1_parallel` (openjpeg/src/lib/openjp2/dwt.c:2593).
pub fn opj_dwt_decode_partial_1_parallel(
    a: &mut [i32],
    nb_cols: u32,
    dn: i32,
    sn: i32,
    cas: i32,
    win_l_x0: i32,
    win_l_x1: i32,
    win_h_x0: i32,
    win_h_x1: i32,
) {
    {
        let _ = nb_cols;
        macro_rules! s_off {
            ($i:expr, $off:expr) => {
                a[($i as usize) * 2 * 4 + $off as usize]
            };
        }
        macro_rules! d_off {
            ($i:expr, $off:expr) => {
                a[(1 + ($i as usize) * 2) * 4 + $off as usize]
            };
        }
        macro_rules! s__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    a[$off as usize]
                } else if $i >= sn {
                    a[((sn - 1) as usize) * 2 * 4 + $off as usize]
                } else {
                    a[($i as usize) * 2 * 4 + $off as usize]
                }
            };
        }
        macro_rules! d__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    a[4 + $off as usize]
                } else if $i >= dn {
                    a[(1 + ((dn - 1) as usize) * 2) * 4 + $off as usize]
                } else {
                    a[(1 + ($i as usize) * 2) * 4 + $off as usize]
                }
            };
        }
        macro_rules! ss__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    a[$off as usize]
                } else if $i >= dn {
                    a[((dn - 1) as usize) * 2 * 4 + $off as usize]
                } else {
                    a[($i as usize) * 2 * 4 + $off as usize]
                }
            };
        }
        macro_rules! dd__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    a[4 + $off as usize]
                } else if $i >= sn {
                    a[(1 + ((sn - 1) as usize) * 2) * 4 + $off as usize]
                } else {
                    a[(1 + ($i as usize) * 2) * 4 + $off as usize]
                }
            };
        }

        if cas == 0 {
            if dn > 0 || sn > 1 {
                let mut i = win_l_x0;
                if i < win_l_x1 {
                    for off in 0..4 {
                        s_off!(i, off) = s_off!(i, off).wrapping_sub(
                            d__off!(i - 1, off)
                                .wrapping_add(d__off!(i, off))
                                .wrapping_add(2)
                                >> 2,
                        );
                    }
                    i += 1;
                    let mut i_max = win_l_x1;
                    if i_max > dn {
                        i_max = dn;
                    }
                    while i < i_max {
                        for off in 0..4 {
                            s_off!(i, off) = s_off!(i, off).wrapping_sub(
                                d_off!(i - 1, off)
                                    .wrapping_add(d_off!(i, off))
                                    .wrapping_add(2)
                                    >> 2,
                            );
                        }
                        i += 1;
                    }
                    while i < win_l_x1 {
                        for off in 0..4 {
                            s_off!(i, off) = s_off!(i, off).wrapping_sub(
                                d__off!(i - 1, off)
                                    .wrapping_add(d__off!(i, off))
                                    .wrapping_add(2)
                                    >> 2,
                            );
                        }
                        i += 1;
                    }
                }

                i = win_h_x0;
                if i < win_h_x1 {
                    let mut i_max = win_h_x1;
                    if i_max >= sn {
                        i_max = sn - 1;
                    }
                    while i < i_max {
                        for off in 0..4 {
                            d_off!(i, off) = d_off!(i, off)
                                .wrapping_add(s_off!(i, off).wrapping_add(s_off!(i + 1, off)) >> 1);
                        }
                        i += 1;
                    }
                    while i < win_h_x1 {
                        for off in 0..4 {
                            d_off!(i, off) = d_off!(i, off).wrapping_add(
                                s__off!(i, off).wrapping_add(s__off!(i + 1, off)) >> 1,
                            );
                        }
                        i += 1;
                    }
                }
            }
        } else if sn == 0 && dn == 1 {
            for off in 0..4 {
                s_off!(0, off) /= 2;
            }
        } else {
            let mut i = win_l_x0;
            while i < win_l_x1 {
                for off in 0..4 {
                    d_off!(i, off) = d_off!(i, off).wrapping_sub(
                        ss__off!(i, off)
                            .wrapping_add(ss__off!(i + 1, off))
                            .wrapping_add(2)
                            >> 2,
                    );
                }
                i += 1;
            }
            i = win_h_x0;
            while i < win_h_x1 {
                for off in 0..4 {
                    s_off!(i, off) = s_off!(i, off)
                        .wrapping_add(dd__off!(i, off).wrapping_add(dd__off!(i - 1, off)) >> 1);
                }
                i += 1;
            }
        }
    }
}

/// Original C function: `opj_dwt_get_band_coordinates` (openjpeg/src/lib/openjp2/dwt.c:2735).
pub fn opj_dwt_get_band_coordinates(
    tilec: &tcd::opj_tcd_tilecomp,
    resno: u32,
    bandno: u32,
    tcx0: u32,
    tcy0: u32,
    tcx1: u32,
    tcy1: u32,
    tbx0: Option<&mut u32>,
    tby0: Option<&mut u32>,
    tbx1: Option<&mut u32>,
    tby1: Option<&mut u32>,
) {
    // Saturating / 64-bit so out-of-range level counts cannot panic (C would
    // shift out of range); identical results for nb <= 32.
    let nb = if resno == 0 {
        tilec.numresolutions.saturating_sub(1)
    } else {
        tilec.numresolutions.saturating_sub(resno)
    };
    let x0b = u64::from(bandno & 1);
    let y0b = u64::from((bandno >> 1) & 1);
    let coord = |tc: u32, ob: u64| -> u32 {
        let tc = u64::from(tc);
        if nb == 0 {
            tc as u32
        } else if nb > 33 {
            // tc < 2^32 <= 2^(nb-1): `tc <= 2^(nb-1) * ob` or the ceil-division
            // by 2^nb is 1 at most; for ob = 0 it is ceil(tc / 2^nb).
            u32::from(ob == 0 && tc > 0)
        } else if tc <= (1u64 << (nb - 1)) * ob {
            0
        } else {
            (tc - (1u64 << (nb - 1)) * ob).div_ceil(1u64 << nb) as u32
        }
    };
    if let Some(tbx0) = tbx0 {
        *tbx0 = coord(tcx0, x0b);
    }
    if let Some(tby0) = tby0 {
        *tby0 = coord(tcy0, y0b);
    }
    if let Some(tbx1) = tbx1 {
        *tbx1 = coord(tcx1, x0b);
    }
    if let Some(tby1) = tby1 {
        *tby1 = coord(tcy1, y0b);
    }
}

/// Original C function: `opj_dwt_segment_grow` (openjpeg/src/lib/openjp2/dwt.c:2777).
pub fn opj_dwt_segment_grow(filter_width: u32, max_size: u32, start: &mut u32, end: &mut u32) {
    *start = start.saturating_sub(filter_width);
    *end = end.saturating_add(filter_width);
    *end = (*end).min(max_size);
}

/// Original C function: `opj_dwt_init_sparse_array` (openjpeg/src/lib/openjp2/dwt.c:2788).
pub fn opj_dwt_init_sparse_array(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Option<Box<sparse_array::SparseArrayInt32>> {
    let resolutions = decoded_resolutions(tilec, numres).ok()?;
    let (w, h) = res_dims(&resolutions[numres as usize - 1]).ok()?;
    let mut sa = sparse_array::SparseArrayInt32::create(w, h, w.min(64), h.min(64)).ok()?;

    for (resno, res) in resolutions.iter().enumerate() {
        let nb_precincts = (res.pw as usize).checked_mul(res.ph as usize)?;
        let bands = res.bands.get(..res.numbands as usize)?;
        for band in bands {
            // Band offsets inside the resolution: HL/HH (bit 0) start after the
            // previous resolution's width, LH/HH (bit 1) after its height.
            let mut off_x = 0u32;
            let mut off_y = 0u32;
            if (band.bandno & 3) != 0 {
                let pres = resolutions.get(resno.checked_sub(1)?)?;
                if (band.bandno & 1) != 0 {
                    off_x = (pres.x1 - pres.x0) as u32;
                }
                if (band.bandno & 2) != 0 {
                    off_y = (pres.y1 - pres.y0) as u32;
                }
            }
            for precinct in band.precincts_storage.get(..nb_precincts)? {
                let nb_cblks = (precinct.cw as usize).checked_mul(precinct.ch as usize)?;
                if nb_cblks == 0 {
                    continue;
                }
                // `cblks` is the cached pointer of `cblks_dec_storage` on decode.
                let tcd::TcdCblks::Dec(cblks_ptr) = precinct.cblks else {
                    return None;
                };
                if !core::ptr::eq(cblks_ptr, precinct.cblks_dec_storage.as_ptr()) {
                    return None;
                }
                for cblk in precinct.cblks_dec_storage.get(..nb_cblks)? {
                    if cblk.decoded_data.is_null() {
                        continue;
                    }
                    if cblk.x1 < cblk.x0 || cblk.y1 < cblk.y0 {
                        return None;
                    }
                    let x = (cblk.x0.wrapping_sub(band.x0) as u32).wrapping_add(off_x);
                    let y = (cblk.y0.wrapping_sub(band.y0) as u32).wrapping_add(off_y);
                    let cblk_w = (cblk.x1 - cblk.x0) as u32;
                    let cblk_h = (cblk.y1 - cblk.y0) as u32;
                    // `decoded_data` is the cached pointer of `decoded_data_storage`.
                    if !core::ptr::eq(cblk.decoded_data, cblk.decoded_data_storage.as_ptr()) {
                        return None;
                    }
                    let n = (cblk_w as usize).checked_mul(cblk_h as usize)?;
                    let decoded_data = cblk.decoded_data_storage.get(..n)?;
                    sa.write(
                        x,
                        y,
                        x.saturating_add(cblk_w),
                        y.saturating_add(cblk_h),
                        decoded_data,
                        1,
                        cblk_w,
                        true,
                    )
                    .ok()?;
                }
            }
        }
    }

    Some(sa)
}

/// Copy the decoded window of the highest decoded resolution from the sparse
/// array into `tilec.data_win` (shared tail of both partial decoders).
fn opj_dwt_read_data_win(
    sa: &mut sparse_array::SparseArrayInt32,
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    let tr_max = &tilec.resolutions_storage[numres as usize - 1];
    let (x0, y0) = (tr_max.x0 as u32, tr_max.y0 as u32);
    let (wx0, wy0, wx1, wy1) = (tr_max.win_x0, tr_max.win_y0, tr_max.win_x1, tr_max.win_y1);
    if wx1 < wx0 || wy1 < wy0 {
        return Err(DwtError::InvalidGeometry);
    }
    let win_w = wx1 - wx0;
    let need = (win_w as usize)
        .checked_mul((wy1 - wy0) as usize)
        .ok_or(DwtError::BufferSizeOverflow)?;
    if need == 0 {
        // The C read of an empty region is a forgiving no-op.
        return Ok(());
    }
    // `data_win` is the cached pointer of `data_win_storage` (tcd).
    if !core::ptr::eq(tilec.data_win, tilec.data_win_storage.as_ptr()) {
        return Err(DwtError::InvalidGeometry);
    }
    let data_win = tilec
        .data_win_storage
        .get_mut(..need)
        .ok_or(DwtError::InvalidGeometry)?;
    // Unsigned wrap-around as in C: a window outside the resolution yields an
    // invalid region, which the forgiving read ignores.
    sa.read(
        wx0.wrapping_sub(x0),
        wy0.wrapping_sub(y0),
        wx1.wrapping_sub(x0),
        wy1.wrapping_sub(y0),
        data_win,
        1,
        win_w,
        true,
    )
    .map_err(|_| DwtError::SparseArray)
}

/// Window of interest of one decomposition level, in subband coordinates,
/// grown by the filter support, plus the matching window in the level's own
/// (interleaved) coordinates. Shared by the 5/3 and 9/7 partial decoders.
struct PartialWindows {
    ll_x0: u32,
    ll_x1: u32,
    ll_y0: u32,
    ll_y1: u32,
    hl_x0: u32,
    hl_x1: u32,
    lh_y0: u32,
    lh_y1: u32,
    tr_x0: u32,
    tr_x1: u32,
    tr_y0: u32,
    tr_y1: u32,
}

/// Original C: the window computation inside `opj_dwt_decode_partial_tile` /
/// `opj_dwt_decode_partial_97` (openjpeg/src/lib/openjp2/dwt.c:2900, 3940).
fn opj_dwt_partial_windows(
    tilec: &tcd::opj_tcd_tilecomp,
    resno: u32,
    tr: &tcd::opj_tcd_resolution,
    filter_width: u32,
    h: (u32, u32, i32),
    v: (u32, u32, i32),
    rw: u32,
    rh: u32,
) -> PartialWindows {
    let (h_sn, h_dn, h_cas) = h;
    let (v_sn, v_dn, v_cas) = v;
    let (tcx0, tcy0, tcx1, tcy1) = (tilec.win_x0, tilec.win_y0, tilec.win_x1, tilec.win_y1);
    let (mut ll_x0, mut ll_y0, mut ll_x1, mut ll_y1) = (0, 0, 0, 0);
    let (mut hl_x0, mut hl_x1, mut lh_y0, mut lh_y1) = (0, 0, 0, 0);
    opj_dwt_get_band_coordinates(
        tilec,
        resno,
        0,
        tcx0,
        tcy0,
        tcx1,
        tcy1,
        Some(&mut ll_x0),
        Some(&mut ll_y0),
        Some(&mut ll_x1),
        Some(&mut ll_y1),
    );
    opj_dwt_get_band_coordinates(
        tilec,
        resno,
        1,
        tcx0,
        tcy0,
        tcx1,
        tcy1,
        Some(&mut hl_x0),
        None,
        Some(&mut hl_x1),
        None,
    );
    opj_dwt_get_band_coordinates(
        tilec,
        resno,
        2,
        tcx0,
        tcy0,
        tcx1,
        tcy1,
        None,
        Some(&mut lh_y0),
        None,
        Some(&mut lh_y1),
    );

    // Band origins in tile-component coordinates (C casts them to unsigned).
    let tr_ll_x0 = tr.bands[1].x0 as u32;
    let tr_ll_y0 = tr.bands[0].y0 as u32;
    let tr_hl_x0 = tr.bands[0].x0 as u32;
    let tr_lh_y0 = tr.bands[1].y0 as u32;

    ll_x0 = ll_x0.saturating_sub(tr_ll_x0);
    ll_y0 = ll_y0.saturating_sub(tr_ll_y0);
    ll_x1 = ll_x1.saturating_sub(tr_ll_x0);
    ll_y1 = ll_y1.saturating_sub(tr_ll_y0);
    hl_x0 = hl_x0.saturating_sub(tr_hl_x0);
    hl_x1 = hl_x1.saturating_sub(tr_hl_x0);
    lh_y0 = lh_y0.saturating_sub(tr_lh_y0);
    lh_y1 = lh_y1.saturating_sub(tr_lh_y0);

    opj_dwt_segment_grow(filter_width, h_sn, &mut ll_x0, &mut ll_x1);
    opj_dwt_segment_grow(filter_width, h_dn, &mut hl_x0, &mut hl_x1);
    opj_dwt_segment_grow(filter_width, v_sn, &mut ll_y0, &mut ll_y1);
    opj_dwt_segment_grow(filter_width, v_dn, &mut lh_y0, &mut lh_y1);

    // C: `opj_uint_min(2 * a, 2 * b + 1)` etc. in 32-bit unsigned arithmetic.
    // The end points are clamped to the level size; an inverted window
    // (`x0 >= x1`, only from inconsistent tcd state) makes every consumer a
    // no-op, as in C.
    let dbl = |x: u32| x.wrapping_mul(2);
    let dbl1 = |x: u32| x.wrapping_mul(2).wrapping_add(1);
    let (tr_x0, tr_x1) = if h_cas == 0 {
        (
            dbl(ll_x0).min(dbl1(hl_x0)),
            dbl(ll_x1).max(dbl1(hl_x1)).min(rw),
        )
    } else {
        (
            dbl(hl_x0).min(dbl1(ll_x0)),
            dbl(hl_x1).max(dbl1(ll_x1)).min(rw),
        )
    };
    let (tr_y0, tr_y1) = if v_cas == 0 {
        (
            dbl(ll_y0).min(dbl1(lh_y0)),
            dbl(ll_y1).max(dbl1(lh_y1)).min(rh),
        )
    } else {
        (
            dbl(lh_y0).min(dbl1(ll_y0)),
            dbl(lh_y1).max(dbl1(ll_y1)).min(rh),
        )
    };

    PartialWindows {
        ll_x0,
        ll_x1,
        ll_y0,
        ll_y1,
        hl_x0,
        hl_x1,
        lh_y0,
        lh_y1,
        tr_x0,
        tr_x1,
        tr_y0,
        tr_y1,
    }
}

/// Original C function: `opj_dwt_decode_partial_tile` (openjpeg/src/lib/openjp2/dwt.c:2844).
pub fn opj_dwt_decode_partial_tile(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    let filter_width = 2u32;
    let resolutions = decoded_resolutions(tilec, numres)?;
    {
        let tr_max = &resolutions[numres as usize - 1];
        if tr_max.x0 == tr_max.x1 || tr_max.y0 == tr_max.y1 {
            return Ok(());
        }
    }
    check_levels(resolutions, None)?;
    let resolutions = level_geometry(resolutions);

    let Some(mut sa) = opj_dwt_init_sparse_array(tilec, numres) else {
        return Err(DwtError::SparseArray);
    };

    if numres == 1 {
        return opj_dwt_read_data_win(&mut sa, tilec, numres);
    }

    let h_mem_size = (opj_dwt_max_resolution(&resolutions) as usize)
        .checked_mul(4)
        .ok_or(DwtError::BufferSizeOverflow)?;
    // C shares `h.mem` between the horizontal and the (4-column) vertical pass;
    // they run sequentially, so one scratch serves both.
    let mut scratch = vec![0; h_mem_size];

    let mut h = DwtLocal::default();
    let mut v = DwtLocal::default();
    let (mut rw, mut rh) = res_dims(&resolutions[0])?;
    for resno in 1..numres {
        let tr = &resolutions[resno as usize];
        h.sn = rw as i32;
        v.sn = rh as i32;
        rw = (tr.x1 - tr.x0) as u32;
        rh = (tr.y1 - tr.y0) as u32;
        h.dn = (rw - h.sn as u32) as i32;
        h.cas = (tr.x0 & 1) as i32;
        v.dn = (rh - v.sn as u32) as i32;
        v.cas = (tr.y0 & 1) as i32;

        let win = opj_dwt_partial_windows(
            tilec,
            resno,
            tr,
            filter_width,
            (h.sn as u32, h.dn as u32, h.cas),
            (v.sn as u32, v.dn as u32, v.cas),
            rw,
            rh,
        );

        for j in 0..rh {
            if (j >= win.ll_y0 && j < win.ll_y1)
                || (j >= win.lh_y0.saturating_add(v.sn as u32)
                    && j < win.lh_y1.saturating_add(v.sn as u32))
            {
                // Avoids signed overflow on uninitialised memory in C (see
                // dwt.c); kept for identical results.
                if win.tr_x1 >= 1 && win.tr_x1 < rw {
                    scratch[(win.tr_x1 - 1) as usize] = 0;
                }
                if win.tr_x1 < rw {
                    scratch[win.tr_x1 as usize] = 0;
                }
                opj_dwt_interleave_partial_h(
                    &mut scratch,
                    h.cas,
                    &mut sa,
                    j,
                    h.sn as u32,
                    win.ll_x0,
                    win.ll_x1,
                    win.hl_x0,
                    win.hl_x1,
                )?;
                // Window ends are clamped to sn/dn (<= i32::MAX); clamping the
                // starts to the ends keeps inverted windows a no-op, as in C.
                opj_dwt_decode_partial_1(
                    &mut scratch,
                    h.dn,
                    h.sn,
                    h.cas,
                    win.ll_x0.min(win.ll_x1) as i32,
                    win.ll_x1 as i32,
                    win.hl_x0.min(win.hl_x1) as i32,
                    win.hl_x1 as i32,
                );
                if win.tr_x0 < win.tr_x1 {
                    let h_row = &scratch[win.tr_x0 as usize..win.tr_x1 as usize];
                    sa.write(win.tr_x0, j, win.tr_x1, j + 1, h_row, 1, 0, true)
                        .map_err(|_| DwtError::SparseArray)?;
                }
            }
        }

        let mut i = win.tr_x0;
        while i < win.tr_x1 {
            let nb_cols = 4.min(win.tr_x1 - i);
            opj_dwt_interleave_partial_v(
                &mut scratch,
                v.cas,
                &mut sa,
                i,
                nb_cols,
                v.sn as u32,
                win.ll_y0,
                win.ll_y1,
                win.lh_y0,
                win.lh_y1,
            )?;
            opj_dwt_decode_partial_1_parallel(
                &mut scratch,
                nb_cols,
                v.dn,
                v.sn,
                v.cas,
                win.ll_y0.min(win.ll_y1) as i32,
                win.ll_y1 as i32,
                win.lh_y0.min(win.lh_y1) as i32,
                win.lh_y1 as i32,
            );
            if win.tr_y0 < win.tr_y1 {
                let v_cols_len = ((win.tr_y1 - win.tr_y0 - 1) * 4 + nb_cols) as usize;
                let start = 4 * win.tr_y0 as usize;
                let v_cols = &scratch[start..start + v_cols_len];
                sa.write(i, win.tr_y0, i + nb_cols, win.tr_y1, v_cols, 1, 4, true)
                    .map_err(|_| DwtError::SparseArray)?;
            }
            i += nb_cols;
        }
    }

    opj_dwt_read_data_win(&mut sa, tilec, numres)
}

/// Original C function: `opj_v8dwt_interleave_h` (openjpeg/src/lib/openjp2/dwt.c:3090).
///
/// `a` starts at the first of `remaining_height` (at most 8 are read) rows of
/// stride `width`.
pub fn opj_v8dwt_interleave_h(dwt: &mut V8DwtLocal, a: &[f32], width: u32, remaining_height: u32) {
    let cas = dwt.cas as usize;
    let sn = dwt.sn as usize;
    let width = width as usize;
    let rows = (remaining_height as usize).min(NB_ELTS_V8);
    // Select each subband from the original slice. On odd widths the
    // low-pass band has one more sample than the high-pass band.
    for (parity, a, x0, x1) in [
        (cas, a, dwt.win_l_x0, dwt.win_l_x1),
        (1 - cas, &a[sn..], dwt.win_h_x0, dwt.win_h_x1),
    ] {
        if x0 >= x1 {
            continue;
        }
        let (x0, x1) = (x0 as usize, x1 as usize);
        // Every column `x0..x1` of `rows` rows is read, and lands in the V8 slot
        // `parity + 2 * i`; check the extremes once so the copies below (and the
        // unchecked SSE transpose) stay in bounds.
        assert!((x1 - 1) + (rows - 1) * width < a.len());
        let wavelet = &mut dwt.wavelet_storage[..parity + 2 * (x1 - 1) + 1];
        if rows == NB_ELTS_V8 {
            // Fast path: exactly NB_ELTS_V8 (=8) rows, the common case. This
            // is an 8x8 transpose (strided column loads -> contiguous
            // wavelet stores). Done with SSE so the compiler keeps xmm
            // codegen; the scalar loop gets auto-widened by LLVM into an
            // AVX-512 gather that downclocks the core (the C reference stays
            // at SSE). Byte-identical to the scalar transpose.
            #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
            if std::is_x86_feature_detected!("sse") {
                // SAFETY: sse detected. The kernel reads `a[c + k * width]`
                // (8 contiguous lanes per block, blocks within `x0..x1`) for
                // `k < 8`, all `< a.len()` by the assert above, and writes the
                // 8 lanes of V8 slots `parity + 2 * c`, `c < x1`, which are
                // inside `wavelet` (sliced above). `bi` is derived from
                // `wavelet`, `a` is a distinct shared borrow.
                unsafe {
                    let bi = v8_as_f32_mut(wavelet).as_mut_ptr().add(parity * NB_ELTS_V8);
                    x86_simd::interleave_h_pass_sse(
                        bi,
                        a.as_ptr(),
                        a.len(),
                        width,
                        x0 as u32,
                        x1 as u32,
                    );
                }
                continue;
            }
        }
        for i in x0..x1 {
            let dst = &mut wavelet[parity + 2 * i].f;
            for (k, d) in dst.iter_mut().take(rows).enumerate() {
                *d = a[i + k * width];
            }
        }
    }
}

/// Original C function: `opj_v8dwt_interleave_partial_h` (openjpeg/src/lib/openjp2/dwt.c:3174).
pub fn opj_v8dwt_interleave_partial_h(
    dwt: &mut V8DwtLocal,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_line: u32,
    remaining_height: u32,
) -> Result<(), DwtError> {
    let cas = dwt.cas as usize;
    let sn = dwt.sn as u32;
    let lanes = v8_as_i32_mut(&mut dwt.wavelet_storage);
    for i in 0..remaining_height.min(NB_ELTS_V8 as u32) {
        // C: `(OPJ_INT32*)(dwt->wavelet + cas + 2 * win_l_x0) + i`, stride
        // `2 * NB_ELTS_V8` (every other V8, lane `i`).
        for (parity, x0, x1, sa_x0) in [
            (cas, dwt.win_l_x0, dwt.win_l_x1, dwt.win_l_x0),
            (
                1 - cas,
                dwt.win_h_x0,
                dwt.win_h_x1,
                sn.saturating_add(dwt.win_h_x0),
            ),
        ] {
            if x1 <= x0 {
                // Empty window: the forgiving C read is a no-op.
                continue;
            }
            let len = (x1 - x0 - 1) as usize * 2 * NB_ELTS_V8 + 1;
            let off = (parity + 2 * x0 as usize) * NB_ELTS_V8 + i as usize;
            let dest = lanes
                .get_mut(off..off + len)
                .ok_or(DwtError::InvalidGeometry)?;
            sa.read(
                sa_x0,
                sa_line + i,
                sa_x0.saturating_add(x1 - x0),
                sa_line + i + 1,
                dest,
                2 * NB_ELTS_V8 as u32,
                0,
                true,
            )
            .map_err(|_| DwtError::SparseArray)?;
        }
    }
    Ok(())
}

/// Original C function: `opj_v8dwt_interleave_v` (openjpeg/src/lib/openjp2/dwt.c:3200).
///
/// `a` starts at the first of `nb_elts_read` (at most 8) columns of rows of
/// stride `width`.
pub fn opj_v8dwt_interleave_v(dwt: &mut V8DwtLocal, a: &[f32], width: u32, nb_elts_read: u32) {
    let nb = (nb_elts_read as usize).min(NB_ELTS_V8);
    let width = width as usize;
    opj_v8dwt_interleave_v_rows(dwt, nb, |r| &a[r * width..r * width + nb]);
}

/// `opj_v8dwt_interleave_v` over a row accessor: `row(r)` returns (at least)
/// the `nb` samples of row `r` of the column group.
#[inline]
fn opj_v8dwt_interleave_v_rows<'a>(
    dwt: &mut V8DwtLocal,
    nb: usize,
    row: impl Fn(usize) -> &'a [f32],
) {
    let cas = dwt.cas as usize;
    let sn = dwt.sn as usize;
    for (parity, first_row, x0, x1) in [
        (cas, 0, dwt.win_l_x0, dwt.win_l_x1),
        (1 - cas, sn, dwt.win_h_x0, dwt.win_h_x1),
    ] {
        if nb == NB_ELTS_V8 {
            // Common case: fixed-size copy (a variable-length one compiles to a
            // `memmove` call per row).
            for i in x0 as usize..x1 as usize {
                let src: &[f32; NB_ELTS_V8] = row(first_row + i)[..NB_ELTS_V8].try_into().unwrap();
                dwt.wavelet_storage[parity + 2 * i].f = *src;
            }
        } else {
            for i in x0 as usize..x1 as usize {
                dwt.wavelet_storage[parity + 2 * i].f[..nb]
                    .copy_from_slice(&row(first_row + i)[..nb]);
            }
        }
    }
}

/// Original C function: `opj_v8dwt_interleave_partial_v` (openjpeg/src/lib/openjp2/dwt.c:3222).
pub fn opj_v8dwt_interleave_partial_v(
    dwt: &mut V8DwtLocal,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_col: u32,
    nb_elts_read: u32,
) -> Result<(), DwtError> {
    if nb_elts_read == 0 {
        return Ok(());
    }
    let cas = dwt.cas as usize;
    let sn = dwt.sn as u32;
    let lanes = v8_as_i32_mut(&mut dwt.wavelet_storage);
    for (parity, y0, y1, sa_y0) in [
        (cas, dwt.win_l_x0, dwt.win_l_x1, dwt.win_l_x0),
        (
            1 - cas,
            dwt.win_h_x0,
            dwt.win_h_x1,
            sn.saturating_add(dwt.win_h_x0),
        ),
    ] {
        if y1 <= y0 {
            continue;
        }
        let len = (y1 - y0 - 1) as usize * 2 * NB_ELTS_V8 + nb_elts_read as usize;
        let off = (parity + 2 * y0 as usize) * NB_ELTS_V8;
        let dest = lanes
            .get_mut(off..off + len)
            .ok_or(DwtError::InvalidGeometry)?;
        sa.read(
            sa_col,
            sa_y0,
            sa_col + nb_elts_read,
            sa_y0.saturating_add(y1 - y0),
            dest,
            1,
            2 * NB_ELTS_V8 as u32,
            true,
        )
        .map_err(|_| DwtError::SparseArray)?;
    }
    Ok(())
}

// The C SSE/NEON `opj_v8dwt_decode_step{1,2}_{sse,neon}` variants were unused
// scalar-delegating stubs in this translation and have been removed.

/// Original C function: `opj_v8dwt_decode_step1` (openjpeg/src/lib/openjp2/dwt.c:3366).
///
/// The `_sse` path (openjpeg `opj_v8dwt_decode_step1_sse`) vectorises the two
/// `__m128` halves of each `V8`; it is bit-identical to the scalar multiply.
pub fn opj_v8dwt_decode_step1(w: &mut [V8], off: usize, start: u32, end: u32, c: f32) {
    if start >= end {
        return;
    }
    // Last V8 touched is `off + 2 * (end - 1)`.
    assert!(off + 2 * (end as usize - 1) < w.len());
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    if std::is_x86_feature_detected!("sse") {
        // SAFETY: sse detected; every index `off + 2 * i`, `start <= i < end`,
        // is in bounds by the assert above.
        unsafe { x86_simd::v8dwt_decode_step1_sse(w, off, start, end, c) };
        return;
    }
    opj_v8dwt_decode_step1_scalar(w, off, start, end, c);
}

fn opj_v8dwt_decode_step1_scalar(w: &mut [V8], off: usize, start: u32, end: u32, c: f32) {
    let mut i = start;
    while i < end {
        let v = &mut w[off + i as usize * 2];
        for j in 0..NB_ELTS_V8 {
            v.f[j] *= c;
        }
        i += 1;
    }
}

/// Original C function: `opj_v8dwt_decode_step2` (openjpeg/src/lib/openjp2/dwt.c:3386).
///
/// The `_sse` path (openjpeg `opj_v8dwt_decode_step2_sse`) keeps the exact scalar
/// operation order (`(l + w) * c` then add, no FMA), so it is bit-identical.
pub fn opj_v8dwt_decode_step2(
    w: &mut [V8],
    l_off: usize,
    w_off: usize,
    start: u32,
    end: u32,
    m: u32,
    c: f32,
) {
    // An empty window changes nothing inside the line. (C still runs the
    // `m < end` tail when `start == end == m + 1`, but with `fw` advanced past
    // the loop that never ran, so it updates V8 `w_off + 2 * m + 1`, which is
    // always beyond the `sn + dn` line: stale scratch, or past the allocation
    // for the widest level.)
    if start >= end {
        return;
    }
    // Bounds of the V8 indices the lifting step touches (computed exactly as
    // the kernels walk them). For consistent geometry (see `check_levels`)
    // they are always inside the 1-D transform; inconsistent windows -- where
    // C would read/write outside the line -- skip the step instead.
    let Some(need) = opj_v8dwt_decode_step2_extent(l_off, w_off, start, end, m) else {
        debug_assert!(false, "opj_v8dwt_decode_step2: inconsistent window");
        return;
    };
    if need > w.len() {
        debug_assert!(false, "opj_v8dwt_decode_step2: window outside the line");
        return;
    }
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    if std::is_x86_feature_detected!("sse") {
        // SAFETY: sse detected; all indices touched are `< need <= w.len()`
        // and `fw - 1` never underflows (checked by the extent helper).
        unsafe { x86_simd::v8dwt_decode_step2_sse(w, l_off, w_off, start, end, m, c) };
        return;
    }
    opj_v8dwt_decode_step2_scalar(w, l_off, w_off, start, end, m, c);
}

/// One past the largest V8 index touched by `opj_v8dwt_decode_step2`, or
/// `None` if `fw - 1` would underflow or the tail precondition `m + 1 == end`
/// does not hold.
fn opj_v8dwt_decode_step2_extent(
    l_off: usize,
    w_off: usize,
    start: u32,
    end: u32,
    m: u32,
) -> Option<usize> {
    let imax = end.min(m);
    let (mut fl, mut fw) = (l_off, w_off);
    if start > 0 {
        fw = w_off + 2 * start as usize;
        fl = fw - 2;
    }
    let mut need = 0usize;
    if start < imax {
        if fw == 0 {
            return None;
        }
        let last_fw = w_off + 2 * (imax as usize - 1);
        need = need.max(fl + 1).max(last_fw + 1);
        fl = last_fw;
        fw = last_fw + 2;
    }
    if m < end {
        if m + 1 != end || fw == 0 {
            return None;
        }
        need = need.max(fl + 1).max(fw);
    }
    Some(need)
}

fn opj_v8dwt_decode_step2_scalar(
    w: &mut [V8],
    l_off: usize,
    w_off: usize,
    start: u32,
    end: u32,
    m: u32,
    mut c: f32,
) {
    // Indices are in V8 units: each `*mut f32` step of 2*NB_ELTS_V8 == 2 V8s,
    // and `.sub(NB_ELTS_V8)` == the previous V8.
    let mut fl = l_off;
    let mut fw = w_off;
    let imax = end.min(m);
    if start > 0 {
        fw += 2 * start as usize;
        fl = fw - 2;
    }
    let mut i = start;
    while i < imax {
        for j in 0..NB_ELTS_V8 {
            w[fw - 1].f[j] += (w[fl].f[j] + w[fw].f[j]) * c;
        }
        fl = fw;
        fw += 2;
        i += 1;
    }
    if m < end {
        assert!(m + 1 == end);
        c += c;
        for j in 0..NB_ELTS_V8 {
            w[fw - 1].f[j] += w[fl].f[j] * c;
        }
    }
}

/// Original C function: `opj_v8dwt_decode` (openjpeg/src/lib/openjp2/dwt.c:3432).
pub fn opj_v8dwt_decode(dwt: &mut V8DwtLocal) {
    let two_inv_k = 1.625_732_4_f32;
    let (dn, sn, cas) = (dwt.dn, dwt.sn, dwt.cas);
    let (win_l_x0, win_l_x1) = (dwt.win_l_x0, dwt.win_l_x1);
    let (win_h_x0, win_h_x1) = (dwt.win_h_x0, dwt.win_h_x1);
    let (a, b): (usize, usize) = if cas == 0 {
        if !(dn > 0 || sn > 1) {
            return;
        }
        (0, 1)
    } else {
        if !(sn > 0 || dn > 1) {
            return;
        }
        (1, 0)
    };

    // The interleaved 1-D transform touches indices 0..(dn+sn).
    let w = &mut dwt.wavelet_storage[..(dn + sn) as usize];
    opj_v8dwt_decode_step1(w, a, win_l_x0, win_l_x1, OPJ_K);
    opj_v8dwt_decode_step1(w, b, win_h_x0, win_h_x1, two_inv_k);
    opj_v8dwt_decode_step2(
        w,
        b,
        a + 1,
        win_l_x0,
        win_l_x1,
        sn.min(dn - a as i32) as u32,
        -OPJ_DWT_DELTA,
    );
    opj_v8dwt_decode_step2(
        w,
        a,
        b + 1,
        win_h_x0,
        win_h_x1,
        dn.min(sn - b as i32) as u32,
        -OPJ_DWT_GAMMA,
    );
    opj_v8dwt_decode_step2(
        w,
        b,
        a + 1,
        win_l_x0,
        win_l_x1,
        sn.min(dn - a as i32) as u32,
        -OPJ_DWT_BETA,
    );
    opj_v8dwt_decode_step2(
        w,
        a,
        b + 1,
        win_h_x0,
        win_h_x1,
        dn.min(sn - b as i32) as u32,
        -OPJ_DWT_ALPHA,
    );
}

/// 9/7 horizontal deinterleave write-back: scatter the 8-wide `wavelet` scratch
/// (`rw` elements) into 8 consecutive tile rows of stride `w` starting at
/// `aj[0]`. Dispatches to an SSE transpose to keep xmm codegen; the plain scalar
/// loop is auto-widened by LLVM into an AVX-512 scatter that downclocks the
/// core. Byte-identical either way (pure data movement).
#[inline]
fn opj_dwt97_deinterleave_h_writeback(aj: &mut [f32], wavelet: &[V8], rw: usize, w: usize) {
    if rw == 0 {
        return;
    }
    assert!(rw <= w && rw <= wavelet.len() && 7 * w + rw <= aj.len());
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    {
        if std::is_x86_feature_detected!("sse") {
            // SAFETY: sse detected; writes `aj[k + lane * w]` for `k < rw`,
            // `lane < 8` (max `7 * w + rw - 1`) and reads `wavelet[..rw]`, both
            // asserted in bounds above; the two slices are distinct borrows.
            unsafe {
                x86_simd::deinterleave_h_writeback_sse(aj.as_mut_ptr(), wavelet.as_ptr(), rw, w)
            };
            return;
        }
    }
    for (k, v) in wavelet[..rw].iter().enumerate() {
        for lane in 0..NB_ELTS_V8 {
            aj[k + lane * w] = v.f[lane];
        }
    }
}

/// Original C function: `opj_dwt97_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c:3530).
///
/// # Safety
///
/// `payload` must be the `Dwt97DecodeH` job built by `opj_dwt_decode_tile_97`: its raw sample pointer
/// must be valid for reads and writes of every sample in the job's range
/// (the geometry the submitter validated), no other code may access that
/// range until this call returns, and the buffer must outlive the call (the
/// submitter waits for completion through `DwtJobs`).
pub(crate) unsafe fn opj_dwt97_decode_h_func(
    payload: thread::ThreadJobPayload,
    _tls: &mut thread::RustTls,
) {
    let thread::ThreadJobPayload::Dwt97DecodeH(mut job) = payload else {
        panic!("unexpected thread job payload for opj_dwt97_decode_h_fun");
    };
    let (w, rw) = (job.w as usize, job.rw as usize);
    assert!((job.nb_rows % NB_ELTS_V8 as u32) == 0);
    let nb_rows = job.nb_rows as usize;
    if nb_rows == 0 {
        return;
    }
    // SAFETY: `opj_dwt_decode_tile_97` validated that the buffer covers all
    // `rh` rows of stride `w >= rw` and `aj_len` counts the samples from `aj` to
    // the end of the buffer. This job owns rows `0..nb_rows` from `aj`
    // (disjoint from every other job), and only the first
    // `(nb_rows - 1) * w + rw` of them are touched.
    let len = ((nb_rows - 1) * w + rw).min(job.aj_len);
    let rows = unsafe { core::slice::from_raw_parts_mut(job.aj, len) };
    let mut j = 0;
    while j + NB_ELTS_V8 <= nb_rows {
        let block = &mut rows[j * w..];
        opj_v8dwt_interleave_h(&mut job.h, block, job.w, NB_ELTS_V8 as u32);
        opj_v8dwt_decode(&mut job.h);
        opj_dwt97_deinterleave_h_writeback(block, &job.h.wavelet_storage, rw, w);
        j += NB_ELTS_V8;
    }
}

/// Original C function: `opj_dwt97_decode_v_func` (openjpeg/src/lib/openjp2/dwt.c:3579).
///
/// # Safety
///
/// `payload` must be the `Dwt97DecodeV` job built by `opj_dwt_decode_tile_97`: its raw sample pointer
/// must be valid for reads and writes of every sample in the job's range
/// (the geometry the submitter validated), no other code may access that
/// range until this call returns, and the buffer must outlive the call (the
/// submitter waits for completion through `DwtJobs`).
pub(crate) unsafe fn opj_dwt97_decode_v_func(
    payload: thread::ThreadJobPayload,
    _tls: &mut thread::RustTls,
) {
    let thread::ThreadJobPayload::Dwt97DecodeV(mut job) = payload else {
        panic!("unexpected thread job payload for opj_dwt97_decode_v_fun");
    };
    assert!((job.nb_columns % NB_ELTS_V8 as u32) == 0);
    let (w, rh) = (job.w as usize, job.rh as usize);
    let nb_columns = job.nb_columns as usize;
    if nb_columns == 0 || rh == 0 {
        return;
    }
    assert!((rh - 1) * w + nb_columns <= job.aj_len);
    let mut j = 0;
    while j + NB_ELTS_V8 <= nb_columns {
        // SAFETY: the buffer covers `rh` rows of stride `w` from `aj` (`aj_len`
        // asserted above) and this job's columns `0..nb_columns` lie within the
        // level width `rw <= w` (validated by `opj_dwt_decode_tile_97`); jobs
        // own disjoint column ranges (see `StridedCols`).
        let mut view = unsafe { StridedCols::new(job.aj.add(j), w, rh, NB_ELTS_V8) };
        opj_v8dwt_interleave_v_rows(&mut job.v, NB_ELTS_V8, |r| view.row(r));
        opj_v8dwt_decode(&mut job.v);
        for k in 0..rh {
            view.row_mut(k).copy_from_slice(&job.v.wavelet_storage[k].f);
        }
        j += NB_ELTS_V8;
    }
}

/// Original C function: `opj_dwt_decode_tile_97` (openjpeg/src/lib/openjp2/dwt.c:3612).
pub fn opj_dwt_decode_tile_97(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    let resolutions = decoded_resolutions(tilec, numres)?;
    let stride_res = (tilec.minimum_num_resolutions as usize)
        .checked_sub(1)
        .and_then(|i| tilec.resolutions_storage.get(i))
        .ok_or(DwtError::InvalidGeometry)?;
    let w = res_dims(stride_res)?.0;
    if numres == 1 {
        return Ok(());
    }
    let extent = check_levels(resolutions, Some(w))?;
    if extent == 0 {
        // Every level is empty (e.g. an empty tile component, whose sample
        // buffer tcd leaves null): no sample is touched.
        return Ok(());
    }
    let data_len = tile_data_len(tilec)?;
    if extent > data_len {
        return Err(DwtError::InvalidGeometry);
    }
    let resolutions = level_geometry(resolutions);
    let num_threads = thread::opj_thread_pool_get_thread_count(tp.map(|tp| unsafe { tp.as_ref() }));
    let w_us = w as usize;

    let l_data_size = opj_dwt_max_resolution(&resolutions) as usize;
    if l_data_size > usize::MAX / size_of::<V8>() {
        return Err(DwtError::BufferSizeOverflow);
    }
    let mut h = V8DwtLocal {
        wavelet_storage: vec![V8::default(); l_data_size],
        ..V8DwtLocal::default()
    };
    let mut v = V8DwtLocal::default();

    // The tile-component samples, as f32 (the 9/7 path stores floats there).
    let a_base = tilec.data.cast::<f32>();

    let (mut rw, mut rh) = res_dims(&resolutions[0])?;
    for res in &resolutions[1..] {
        h.sn = rw as i32;
        v.sn = rh as i32;
        rw = (res.x1 - res.x0) as u32;
        rh = (res.y1 - res.y0) as u32;
        let rw_us = rw as usize;

        h.dn = (rw - h.sn as u32) as i32;
        h.cas = (res.x0 & 1) as i32;
        h.win_l_x0 = 0;
        h.win_l_x1 = h.sn as u32;
        h.win_h_x0 = 0;
        h.win_h_x1 = h.dn as u32;

        let mut j;
        if num_threads <= 1 || rh < 2 * NB_ELTS_V8 as u32 {
            // SAFETY: `check_levels` + `extent <= data_len` guarantee the buffer
            // covers `rh` rows of stride `w >= rw`; no job is in flight.
            let data = unsafe { core::slice::from_raw_parts_mut(a_base, data_len) };
            j = 0;
            while j + (NB_ELTS_V8 as u32 - 1) < rh {
                let block = &mut data[j as usize * w_us..];
                opj_v8dwt_interleave_h(&mut h, block, w, NB_ELTS_V8 as u32);
                opj_v8dwt_decode(&mut h);
                opj_dwt97_deinterleave_h_writeback(block, &h.wavelet_storage, rw_us, w_us);
                j += NB_ELTS_V8 as u32;
            }
        } else {
            let mut num_jobs = num_threads as u32;
            if (rh / NB_ELTS_V8 as u32) < num_jobs {
                num_jobs = rh / NB_ELTS_V8 as u32;
            }
            let step_j = ((rh / num_jobs) / NB_ELTS_V8 as u32) * NB_ELTS_V8 as u32;
            // Declared after everything the jobs borrow: waits on unwind too.
            let jobs = DwtJobs::new(tp);
            let mut submit_failed = false;
            let mut row = 0usize;
            for jj in 0..num_jobs {
                let nb_rows = if jj + 1 == num_jobs {
                    (rh & !(NB_ELTS_V8 as u32 - 1)) - jj * step_j
                } else {
                    step_j
                };
                let off = row * w_us;
                let job = Box::new(Dwt97DecodeHJob {
                    h: V8DwtLocal {
                        wavelet_storage: vec![V8::default(); l_data_size],
                        dn: h.dn,
                        sn: h.sn,
                        cas: h.cas,
                        win_l_x0: h.win_l_x0,
                        win_l_x1: h.win_l_x1,
                        win_h_x0: h.win_h_x0,
                        win_h_x1: h.win_h_x1,
                    },
                    rw,
                    w,
                    // SAFETY: `row < rh`, so `off < data_len`.
                    aj: unsafe { a_base.add(off) },
                    aj_len: data_len - off,
                    nb_rows,
                });
                row += nb_rows as usize;
                if thread::opj_thread_pool_submit_job(
                    tp.map(|mut tp| unsafe { tp.as_mut() }),
                    opj_dwt97_decode_h_func,
                    thread::ThreadJobPayload::Dwt97DecodeH(job),
                )
                .is_err()
                {
                    submit_failed = true;
                    break;
                }
            }
            // Always wait: queued jobs hold pointers into the sample buffer.
            let finished = jobs.finish();
            if submit_failed {
                return Err(DwtError::ThreadPool);
            }
            finished?;
            j = rh & !(NB_ELTS_V8 as u32 - 1);
        }

        if j < rh {
            // SAFETY: as above; all jobs have completed.
            let data = unsafe { core::slice::from_raw_parts_mut(a_base, data_len) };
            let block = &mut data[j as usize * w_us..];
            opj_v8dwt_interleave_h(&mut h, block, w, rh - j);
            opj_v8dwt_decode(&mut h);
            for k in 0..rw_us {
                for l in 0..(rh - j) as usize {
                    block[k + w_us * l] = h.wavelet_storage[k].f[l];
                }
            }
        }

        v.dn = (rh - v.sn as u32) as i32;
        v.cas = (res.y0 & 1) as i32;
        v.win_l_x0 = 0;
        v.win_l_x1 = v.sn as u32;
        v.win_h_x0 = 0;
        v.win_h_x1 = v.dn as u32;
        let rh_us = rh as usize;

        // C shares one scratch between both passes (`v.wavelet = h.wavelet`).
        core::mem::swap(&mut h.wavelet_storage, &mut v.wavelet_storage);
        let mut col = 0usize;
        if num_threads <= 1 || rw < 2 * NB_ELTS_V8 as u32 {
            if rh_us > 0 {
                // SAFETY: as above.
                let data = unsafe { core::slice::from_raw_parts_mut(a_base, data_len) };
                while col + NB_ELTS_V8 <= rw_us {
                    let cols = &mut data[col..];
                    opj_v8dwt_interleave_v(&mut v, cols, w, NB_ELTS_V8 as u32);
                    opj_v8dwt_decode(&mut v);
                    for k in 0..rh_us {
                        cols[k * w_us..k * w_us + NB_ELTS_V8]
                            .copy_from_slice(&v.wavelet_storage[k].f);
                    }
                    col += NB_ELTS_V8;
                }
            }
        } else {
            // C: `opj_uint_max(num_threads / 2, 2)` (memory-bound; with 2 or 3
            // threads this is still 2 jobs, not 1).
            let mut num_jobs = ((num_threads as u32) / 2).max(2);
            if (rw / NB_ELTS_V8 as u32) < num_jobs {
                num_jobs = rw / NB_ELTS_V8 as u32;
            }
            let step_j = ((rw / num_jobs) / NB_ELTS_V8 as u32) * NB_ELTS_V8 as u32;
            // Declared after everything the jobs borrow: waits on unwind too.
            let jobs = DwtJobs::new(tp);
            let mut submit_failed = false;
            for jj in 0..num_jobs {
                let nb_columns = if jj + 1 == num_jobs {
                    (rw & !(NB_ELTS_V8 as u32 - 1)) - jj * step_j
                } else {
                    step_j
                };
                let job = Box::new(Dwt97DecodeVJob {
                    v: V8DwtLocal {
                        wavelet_storage: vec![V8::default(); l_data_size],
                        dn: v.dn,
                        sn: v.sn,
                        cas: v.cas,
                        win_l_x0: v.win_l_x0,
                        win_l_x1: v.win_l_x1,
                        win_h_x0: v.win_h_x0,
                        win_h_x1: v.win_h_x1,
                    },
                    rh,
                    w,
                    // SAFETY: `col < rw <= data_len`.
                    aj: unsafe { a_base.add(col) },
                    aj_len: data_len - col,
                    nb_columns,
                });
                col += nb_columns as usize;
                if thread::opj_thread_pool_submit_job(
                    tp.map(|mut tp| unsafe { tp.as_mut() }),
                    opj_dwt97_decode_v_func,
                    thread::ThreadJobPayload::Dwt97DecodeV(job),
                )
                .is_err()
                {
                    submit_failed = true;
                    break;
                }
            }
            // Always wait: queued jobs hold pointers into the sample buffer.
            let finished = jobs.finish();
            if submit_failed {
                return Err(DwtError::ThreadPool);
            }
            finished?;
            col = rw_us & !(NB_ELTS_V8 - 1);
        }

        if (rw_us & (NB_ELTS_V8 - 1)) != 0 && rh_us > 0 {
            let nb = rw_us & (NB_ELTS_V8 - 1);
            debug_assert_eq!(col, rw_us - nb);
            // SAFETY: as above; all jobs have completed.
            let data = unsafe { core::slice::from_raw_parts_mut(a_base, data_len) };
            let cols = &mut data[col..];
            opj_v8dwt_interleave_v(&mut v, cols, w, nb as u32);
            opj_v8dwt_decode(&mut v);
            for k in 0..rh_us {
                cols[k * w_us..k * w_us + nb].copy_from_slice(&v.wavelet_storage[k].f[..nb]);
            }
        }
        core::mem::swap(&mut h.wavelet_storage, &mut v.wavelet_storage);
    }

    Ok(())
}

/// Original C function: `opj_dwt_decode_partial_97` (openjpeg/src/lib/openjp2/dwt.c:3835).
pub fn opj_dwt_decode_partial_97(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    // This value matches the maximum left/right extension given in tables F.2
    // and F.3 of the standard.
    let filter_width = 4u32;
    const N: u32 = NB_ELTS_V8 as u32;
    let resolutions = decoded_resolutions(tilec, numres)?;
    {
        let tr_max = &resolutions[numres as usize - 1];
        if tr_max.x0 == tr_max.x1 || tr_max.y0 == tr_max.y1 {
            return Ok(());
        }
    }
    check_levels(resolutions, None)?;
    let resolutions = level_geometry(resolutions);

    let Some(mut sa) = opj_dwt_init_sparse_array(tilec, numres) else {
        return Err(DwtError::SparseArray);
    };

    if numres == 1 {
        return opj_dwt_read_data_win(&mut sa, tilec, numres);
    }

    let l_data_size = opj_dwt_max_resolution(&resolutions) as usize;
    if l_data_size > usize::MAX / size_of::<V8>() {
        return Err(DwtError::BufferSizeOverflow);
    }
    let mut h = V8DwtLocal {
        wavelet_storage: vec![V8::default(); l_data_size],
        ..V8DwtLocal::default()
    };
    let mut v = V8DwtLocal::default();

    let (mut rw, mut rh) = res_dims(&resolutions[0])?;
    for resno in 1..numres {
        let tr = &resolutions[resno as usize];
        h.sn = rw as i32;
        v.sn = rh as i32;
        rw = (tr.x1 - tr.x0) as u32;
        rh = (tr.y1 - tr.y0) as u32;
        h.dn = (rw - h.sn as u32) as i32;
        h.cas = (tr.x0 & 1) as i32;
        v.dn = (rh - v.sn as u32) as i32;
        v.cas = (tr.y0 & 1) as i32;

        let win = opj_dwt_partial_windows(
            tilec,
            resno,
            tr,
            filter_width,
            (h.sn as u32, h.dn as u32, h.cas),
            (v.sn as u32, v.dn as u32, v.cas),
            rw,
            rh,
        );

        // Window ends are clamped to sn/dn by `opj_dwt_segment_grow`; clamping
        // the starts to the ends keeps an inverted window (inconsistent tcd
        // state) an empty one instead of an out-of-line lifting step.
        h.win_l_x0 = win.ll_x0.min(win.ll_x1);
        h.win_l_x1 = win.ll_x1;
        h.win_h_x0 = win.hl_x0.min(win.hl_x1);
        h.win_h_x1 = win.hl_x1;

        let in_rows = |j: u32| {
            (j + (N - 1) >= win.ll_y0 && j < win.ll_y1)
                || (j + (N - 1) >= win.lh_y0.saturating_add(v.sn as u32)
                    && j < win.lh_y1.saturating_add(v.sn as u32))
        };
        let tr_w = win.tr_x1.saturating_sub(win.tr_x0);

        let mut j = 0;
        while j + (N - 1) < rh {
            if in_rows(j) {
                opj_v8dwt_interleave_partial_h(&mut h, &mut sa, j, N.min(rh - j))?;
                opj_v8dwt_decode(&mut h);
                if tr_w > 0 {
                    let start = win.tr_x0 as usize * NB_ELTS_V8;
                    let len = ((N - 1) + (tr_w - 1) * N + 1) as usize;
                    let h_wavelet = &v8_as_i32(&h.wavelet_storage)[start..start + len];
                    sa.write(win.tr_x0, j, win.tr_x1, j + N, h_wavelet, N, 1, true)
                        .map_err(|_| DwtError::SparseArray)?;
                }
            }
            j += N;
        }

        if j < rh && in_rows(j) {
            opj_v8dwt_interleave_partial_h(&mut h, &mut sa, j, rh - j)?;
            opj_v8dwt_decode(&mut h);
            let remaining = rh - j;
            if tr_w > 0 {
                let start = win.tr_x0 as usize * NB_ELTS_V8;
                let len = ((remaining - 1) + (tr_w - 1) * N + 1) as usize;
                let h_wavelet = &v8_as_i32(&h.wavelet_storage)[start..start + len];
                sa.write(win.tr_x0, j, win.tr_x1, rh, h_wavelet, N, 1, true)
                    .map_err(|_| DwtError::SparseArray)?;
            }
        }

        v.win_l_x0 = win.ll_y0.min(win.ll_y1);
        v.win_l_x1 = win.ll_y1;
        v.win_h_x0 = win.lh_y0.min(win.lh_y1);
        v.win_h_x1 = win.lh_y1;

        // C shares one scratch between both passes (`v.wavelet = h.wavelet`).
        core::mem::swap(&mut h.wavelet_storage, &mut v.wavelet_storage);
        let mut j = win.tr_x0;
        while j < win.tr_x1 {
            let nb_elts = N.min(win.tr_x1 - j);
            opj_v8dwt_interleave_partial_v(&mut v, &mut sa, j, nb_elts)?;
            opj_v8dwt_decode(&mut v);
            if win.tr_y0 < win.tr_y1 {
                let start = win.tr_y0 as usize * NB_ELTS_V8;
                let len = ((win.tr_y1 - win.tr_y0 - 1) * N + nb_elts) as usize;
                let v_wavelet = &v8_as_i32(&v.wavelet_storage)[start..start + len];
                sa.write(j, win.tr_y0, j + nb_elts, win.tr_y1, v_wavelet, 1, N, true)
                    .map_err(|_| DwtError::SparseArray)?;
            }
            j += N;
        }
        core::mem::swap(&mut h.wavelet_storage, &mut v.wavelet_storage);
    }

    opj_dwt_read_data_win(&mut sa, tilec, numres)
}

/// Original C function: `opj_dwt_decode_real` (openjpeg/src/lib/openjp2/dwt.c:4070).
pub fn opj_dwt_decode_real(
    whole_tile_decoding: bool,
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    if whole_tile_decoding {
        opj_dwt_decode_tile_97(thread_pool, tilec, numres)
    } else {
        opj_dwt_decode_partial_97(tilec, numres)
    }
}

/// x86 SSE/SSE2 kernels for the vertical 5/3 inverse DWT and the 9/7 float
/// lifting steps.
///
/// Straight translations of the OpenJPEG intrinsic paths (dwt.c), using
/// unaligned load/store since the DWT scratch / tile buffers are not 16-byte
/// aligned here. The 5/3 kernels are pure integer add/sub/arithmetic-shift, so
/// they are bit-exact with the scalar per-column path. The 9/7 kernels vectorise
/// the two `__m128` halves of each `V8` keeping the exact scalar operation order
/// (no FMA), so they are bit-exact with the scalar lifting too. Raw-pointer and
/// intrinsic ops sit in explicit `unsafe` blocks (the crate enforces
/// `deny(unsafe_op_in_unsafe_fn)`).
#[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
mod x86_simd {
    use super::{NB_ELTS_V8, PARALLEL_COLS_53, V8};
    #[cfg(target_arch = "x86")]
    use core::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::*;

    /// `s - ((a + b + 2) >> 2)` — vectorised `SUB(s, SAR(ADD3(a, b, two), 2))`.
    #[target_feature(enable = "sse2")]
    #[inline]
    unsafe fn sub_sar2(s: __m128i, a: __m128i, b: __m128i, two: __m128i) -> __m128i {
        _mm_sub_epi32(
            s,
            _mm_srai_epi32(_mm_add_epi32(_mm_add_epi32(a, b), two), 2),
        )
    }

    /// Vertical inverse 5/3 for `PARALLEL_COLS_53` columns, top-most on even
    /// coordinate. Original: `opj_idwt53_v_cas0_mcols_SIMD` (SSE2 path).
    ///
    /// # Safety
    ///
    /// SSE2 must be available. Requires `len > 1` and the exact cas0 split
    /// `sn == (len + 1) / 2`; `tmp.len() >= PARALLEL_COLS_53 * len`; `base` must be
    /// valid for reads and writes of `PARALLEL_COLS_53` consecutive `i32` at
    /// `base + r * stride` for every `r < len`, and must not overlap `tmp` (the
    /// dispatcher checks this with `check_mcols_bufs`).
    #[target_feature(enable = "sse2")]
    pub unsafe fn idwt53_v_cas0_mcols_sse2(
        tmp: &mut [i32],
        sn: i32,
        len: i32,
        base: *mut i32,
        stride: usize,
    ) {
        assert!(len > 1);
        let sn = sn as usize;
        let len = len as usize;
        let tp = tmp.as_mut_ptr();
        // in_even = &tiledp_col[0]; in_odd = &tiledp_col[sn * stride]
        let odd = sn * stride;
        unsafe {
            let two = _mm_set1_epi32(2);
            let ld = |off: usize| _mm_loadu_si128(base.add(off) as *const __m128i);
            let st = |off: usize, v: __m128i| _mm_storeu_si128(tp.add(off) as *mut __m128i, v);

            let mut s1n_0 = ld(0);
            let mut s1n_1 = ld(4);
            let mut d1n_0 = ld(odd);
            let mut d1n_1 = ld(odd + 4);
            let mut s0n_0 = sub_sar2(s1n_0, d1n_0, d1n_0, two);
            let mut s0n_1 = sub_sar2(s1n_1, d1n_1, d1n_1, two);

            let mut i = 0usize;
            let mut j = 1usize;
            while i + 3 < len {
                let d1c_0 = d1n_0;
                let s0c_0 = s0n_0;
                let d1c_1 = d1n_1;
                let s0c_1 = s0n_1;

                s1n_0 = ld(j * stride);
                s1n_1 = ld(j * stride + 4);
                d1n_0 = ld(odd + j * stride);
                d1n_1 = ld(odd + j * stride + 4);
                s0n_0 = sub_sar2(s1n_0, d1c_0, d1n_0, two);
                s0n_1 = sub_sar2(s1n_1, d1c_1, d1n_1, two);

                st(PARALLEL_COLS_53 * i, s0c_0);
                st(PARALLEL_COLS_53 * i + 4, s0c_1);
                st(
                    PARALLEL_COLS_53 * (i + 1),
                    _mm_add_epi32(d1c_0, _mm_srai_epi32(_mm_add_epi32(s0c_0, s0n_0), 1)),
                );
                st(
                    PARALLEL_COLS_53 * (i + 1) + 4,
                    _mm_add_epi32(d1c_1, _mm_srai_epi32(_mm_add_epi32(s0c_1, s0n_1), 1)),
                );
                i += 2;
                j += 1;
            }

            st(PARALLEL_COLS_53 * i, s0n_0);
            st(PARALLEL_COLS_53 * i + 4, s0n_1);

            if len & 1 != 0 {
                let s = ((len - 1) / 2) * stride;
                let t0 = sub_sar2(ld(s), d1n_0, d1n_0, two);
                st(PARALLEL_COLS_53 * (len - 1), t0);
                st(
                    PARALLEL_COLS_53 * (len - 2),
                    _mm_add_epi32(d1n_0, _mm_srai_epi32(_mm_add_epi32(s0n_0, t0), 1)),
                );
                let t1 = sub_sar2(ld(s + 4), d1n_1, d1n_1, two);
                st(PARALLEL_COLS_53 * (len - 1) + 4, t1);
                st(
                    PARALLEL_COLS_53 * (len - 2) + 4,
                    _mm_add_epi32(d1n_1, _mm_srai_epi32(_mm_add_epi32(s0n_1, t1), 1)),
                );
            } else {
                st(PARALLEL_COLS_53 * (len - 1), _mm_add_epi32(d1n_0, s0n_0));
                st(
                    PARALLEL_COLS_53 * (len - 1) + 4,
                    _mm_add_epi32(d1n_1, s0n_1),
                );
            }

            idwt53_v_final_memcpy(base, tp, len, stride);
        }
    }

    /// Vertical inverse 5/3 for `PARALLEL_COLS_53` columns, top-most on odd
    /// coordinate. Original: `opj_idwt53_v_cas1_mcols_SIMD` (SSE2 path).
    ///
    /// # Safety
    ///
    /// SSE2 must be available. Requires `len > 2` and the exact cas1 split
    /// `sn == len / 2`; otherwise the same buffer requirements as
    /// [`idwt53_v_cas0_mcols_sse2`].
    #[target_feature(enable = "sse2")]
    pub unsafe fn idwt53_v_cas1_mcols_sse2(
        tmp: &mut [i32],
        sn: i32,
        len: i32,
        base: *mut i32,
        stride: usize,
    ) {
        assert!(len > 2);
        let sn = sn as usize;
        let len = len as usize;
        let tp = tmp.as_mut_ptr();
        // in_even = &tiledp_col[sn * stride]; in_odd = &tiledp_col[0]
        let even = sn * stride;
        unsafe {
            let two = _mm_set1_epi32(2);
            let ld = |off: usize| _mm_loadu_si128(base.add(off) as *const __m128i);
            let st = |off: usize, v: __m128i| _mm_storeu_si128(tp.add(off) as *mut __m128i, v);

            let mut s1_0 = ld(even + stride);
            let mut dc_0 = sub_sar2(ld(0), ld(even), s1_0, two);
            st(0, _mm_add_epi32(ld(even), dc_0));
            let mut s1_1 = ld(even + stride + 4);
            let mut dc_1 = sub_sar2(ld(4), ld(even + 4), s1_1, two);
            st(4, _mm_add_epi32(ld(even + 4), dc_1));

            let extra = if len & 1 == 0 { 1usize } else { 0 };
            let mut i = 1usize;
            let mut j = 1usize;
            while i + 2 + extra < len {
                let s2_0 = ld(even + (j + 1) * stride);
                let s2_1 = ld(even + (j + 1) * stride + 4);
                let dn_0 = sub_sar2(ld(j * stride), s1_0, s2_0, two);
                let dn_1 = sub_sar2(ld(j * stride + 4), s1_1, s2_1, two);

                st(PARALLEL_COLS_53 * i, dc_0);
                st(PARALLEL_COLS_53 * i + 4, dc_1);
                st(
                    PARALLEL_COLS_53 * (i + 1),
                    _mm_add_epi32(s1_0, _mm_srai_epi32(_mm_add_epi32(dn_0, dc_0), 1)),
                );
                st(
                    PARALLEL_COLS_53 * (i + 1) + 4,
                    _mm_add_epi32(s1_1, _mm_srai_epi32(_mm_add_epi32(dn_1, dc_1), 1)),
                );
                dc_0 = dn_0;
                s1_0 = s2_0;
                dc_1 = dn_1;
                s1_1 = s2_1;
                i += 2;
                j += 1;
            }
            st(PARALLEL_COLS_53 * i, dc_0);
            st(PARALLEL_COLS_53 * i + 4, dc_1);

            if len & 1 == 0 {
                let s = (len / 2 - 1) * stride;
                let dn_0 = sub_sar2(ld(s), s1_0, s1_0, two);
                let dn_1 = sub_sar2(ld(s + 4), s1_1, s1_1, two);
                st(
                    PARALLEL_COLS_53 * (len - 2),
                    _mm_add_epi32(s1_0, _mm_srai_epi32(_mm_add_epi32(dn_0, dc_0), 1)),
                );
                st(
                    PARALLEL_COLS_53 * (len - 2) + 4,
                    _mm_add_epi32(s1_1, _mm_srai_epi32(_mm_add_epi32(dn_1, dc_1), 1)),
                );
                st(PARALLEL_COLS_53 * (len - 1), dn_0);
                st(PARALLEL_COLS_53 * (len - 1) + 4, dn_1);
            } else {
                st(PARALLEL_COLS_53 * (len - 1), _mm_add_epi32(s1_0, dc_0));
                st(PARALLEL_COLS_53 * (len - 1) + 4, _mm_add_epi32(s1_1, dc_1));
            }

            idwt53_v_final_memcpy(base, tp, len, stride);
        }
    }

    /// Store the row-major `tmp` scratch back to the strided tile columns.
    /// Original: `opj_idwt53_v_final_memcpy`.
    #[target_feature(enable = "sse2")]
    #[inline]
    unsafe fn idwt53_v_final_memcpy(base: *mut i32, tp: *const i32, len: usize, stride: usize) {
        unsafe {
            for r in 0..len {
                _mm_storeu_si128(
                    base.add(r * stride) as *mut __m128i,
                    _mm_loadu_si128(tp.add(PARALLEL_COLS_53 * r) as *const __m128i),
                );
                _mm_storeu_si128(
                    base.add(r * stride + 4) as *mut __m128i,
                    _mm_loadu_si128(tp.add(PARALLEL_COLS_53 * r + 4) as *const __m128i),
                );
            }
        }
    }

    /// 9/7 inverse lifting step 1 (scaling). Original: `opj_v8dwt_decode_step1_sse`.
    ///
    /// # Safety
    ///
    /// SSE must be available. If `start < end`, `off + 2 * (end - 1) < w.len()`
    /// (every touched index `off + 2 * i`, `start <= i < end`, is in bounds).
    #[target_feature(enable = "sse")]
    pub unsafe fn v8dwt_decode_step1_sse(w: &mut [V8], off: usize, start: u32, end: u32, c: f32) {
        let base = w.as_mut_ptr();
        unsafe {
            let vc = _mm_set1_ps(c);
            let mut i = start;
            while i < end {
                let p = (*base.add(off + i as usize * 2)).f.as_mut_ptr();
                _mm_storeu_ps(p, _mm_mul_ps(_mm_loadu_ps(p), vc));
                _mm_storeu_ps(p.add(4), _mm_mul_ps(_mm_loadu_ps(p.add(4)), vc));
                i += 1;
            }
        }
    }

    /// 9/7 inverse lifting step 2. Original: `opj_v8dwt_decode_step2_sse`.
    ///
    /// # Safety
    ///
    /// SSE must be available. `opj_v8dwt_decode_step2_extent(l_off, w_off, start,
    /// end, m)` must be `Some(need)` with `need <= w.len()`: every V8 index the step
    /// reads or writes is then in bounds and `fw - 1` does not underflow.
    #[target_feature(enable = "sse")]
    pub unsafe fn v8dwt_decode_step2_sse(
        w: &mut [V8],
        l_off: usize,
        w_off: usize,
        start: u32,
        end: u32,
        m: u32,
        mut c: f32,
    ) {
        debug_assert_eq!(NB_ELTS_V8, 8);
        let base = w.as_mut_ptr();
        let mut fl = l_off;
        let mut fw = w_off;
        let imax = end.min(m);
        if start > 0 {
            fw += 2 * start as usize;
            fl = fw - 2;
        }
        unsafe {
            let mut vc = _mm_set1_ps(c);
            let mut i = start;
            while i < imax {
                let pl = (*base.add(fl)).f.as_ptr();
                let pw = (*base.add(fw)).f.as_ptr();
                let pwm1 = (*base.add(fw - 1)).f.as_mut_ptr();
                let r0 = _mm_add_ps(
                    _mm_loadu_ps(pwm1),
                    _mm_mul_ps(_mm_add_ps(_mm_loadu_ps(pl), _mm_loadu_ps(pw)), vc),
                );
                _mm_storeu_ps(pwm1, r0);
                let r1 = _mm_add_ps(
                    _mm_loadu_ps(pwm1.add(4)),
                    _mm_mul_ps(
                        _mm_add_ps(_mm_loadu_ps(pl.add(4)), _mm_loadu_ps(pw.add(4))),
                        vc,
                    ),
                );
                _mm_storeu_ps(pwm1.add(4), r1);
                fl = fw;
                fw += 2;
                i += 1;
            }
            if m < end {
                assert!(m + 1 == end);
                c += c;
                vc = _mm_set1_ps(c);
                let pl = (*base.add(fl)).f.as_ptr();
                let pwm1 = (*base.add(fw - 1)).f.as_mut_ptr();
                let r0 = _mm_add_ps(_mm_loadu_ps(pwm1), _mm_mul_ps(_mm_loadu_ps(pl), vc));
                _mm_storeu_ps(pwm1, r0);
                let r1 = _mm_add_ps(
                    _mm_loadu_ps(pwm1.add(4)),
                    _mm_mul_ps(_mm_loadu_ps(pl.add(4)), vc),
                );
                _mm_storeu_ps(pwm1.add(4), r1);
            }
        }
    }

    /// In-register 4x4 `f32` transpose (SSE), used by the 9/7 horizontal
    /// deinterleave write-back. Pure shuffles — no arithmetic.
    #[target_feature(enable = "sse")]
    #[inline]
    unsafe fn transpose4(
        r0: __m128,
        r1: __m128,
        r2: __m128,
        r3: __m128,
    ) -> (__m128, __m128, __m128, __m128) {
        let t0 = _mm_unpacklo_ps(r0, r1);
        let t1 = _mm_unpackhi_ps(r0, r1);
        let t2 = _mm_unpacklo_ps(r2, r3);
        let t3 = _mm_unpackhi_ps(r2, r3);
        (
            _mm_movelh_ps(t0, t2),
            _mm_movehl_ps(t2, t0),
            _mm_movelh_ps(t1, t3),
            _mm_movehl_ps(t3, t1),
        )
    }

    /// Transpose the 8-wide `wavelet` scratch back into 8 consecutive tile rows
    /// of stride `w`, writing `rw` columns. SSE (128-bit) so the compiler keeps
    /// xmm codegen — the equivalent scalar loop gets auto-widened by LLVM into
    /// an AVX-512 scatter that downclocks the core (the C reference stays at
    /// SSE). Pure data movement, byte-identical to the scalar write-back.
    /// `aj` (tile data) and `wavelet` (scratch) never overlap.
    /// Original: the write-back loops of `opj_dwt_decode_tile_97` /
    /// `opj_dwt97_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c).
    ///
    /// # Safety
    ///
    /// SSE must be available. If `rw > 0`: `rw <= w`, `wavelet` must be valid for
    /// reads of `rw` `V8`s, `aj` must be valid for writes of `aj[k + lane * w]` for
    /// `k < rw`, `lane < 8` (i.e. `7 * w + rw` floats), and the two regions must not
    /// overlap.
    #[target_feature(enable = "sse")]
    pub unsafe fn deinterleave_h_writeback_sse(
        aj: *mut f32,
        wavelet: *const V8,
        rw: usize,
        w: usize,
    ) {
        unsafe {
            let wf = wavelet as *const f32; // NB_ELTS_V8 floats per V8
            let mut k = 0usize;
            while k + 4 <= rw {
                let base = wf.add(k * NB_ELTS_V8);
                // low 4 lanes (f[0..4]) of the 4 consecutive columns -> rows 0..4
                let (a0, a1, a2, a3) = transpose4(
                    _mm_loadu_ps(base),
                    _mm_loadu_ps(base.add(NB_ELTS_V8)),
                    _mm_loadu_ps(base.add(2 * NB_ELTS_V8)),
                    _mm_loadu_ps(base.add(3 * NB_ELTS_V8)),
                );
                _mm_storeu_ps(aj.add(k), a0);
                _mm_storeu_ps(aj.add(k + w), a1);
                _mm_storeu_ps(aj.add(k + 2 * w), a2);
                _mm_storeu_ps(aj.add(k + 3 * w), a3);
                // high 4 lanes (f[4..8]) -> rows 4..8
                let (b0, b1, b2, b3) = transpose4(
                    _mm_loadu_ps(base.add(4)),
                    _mm_loadu_ps(base.add(NB_ELTS_V8 + 4)),
                    _mm_loadu_ps(base.add(2 * NB_ELTS_V8 + 4)),
                    _mm_loadu_ps(base.add(3 * NB_ELTS_V8 + 4)),
                );
                _mm_storeu_ps(aj.add(k + 4 * w), b0);
                _mm_storeu_ps(aj.add(k + 5 * w), b1);
                _mm_storeu_ps(aj.add(k + 6 * w), b2);
                _mm_storeu_ps(aj.add(k + 7 * w), b3);
                k += 4;
            }
            while k < rw {
                let v = &*wavelet.add(k);
                for lane in 0..NB_ELTS_V8 {
                    *aj.add(k + lane * w) = v.f[lane];
                }
                k += 1;
            }
        }
    }

    /// Transpose one 8x8 block for the 9/7 horizontal interleave: 8 strided
    /// column loads at columns `i..i+8` (each row a `width` apart) into the
    /// contiguous 8-wide `wavelet` slots `bi + (i+c)*2*NB_ELTS_V8`. SSE only.
    #[target_feature(enable = "sse")]
    #[inline]
    unsafe fn interleave_h_block(bi: *mut f32, a: *const f32, i: usize, width: usize) {
        unsafe {
            // 8 rows (k=0..8), each 8 columns (i..i+8), split lo/hi halves.
            let lo = |k: usize| _mm_loadu_ps(a.add(i + k * width));
            let hi = |k: usize| _mm_loadu_ps(a.add(i + k * width + 4));
            let (l00, l01, l02, l03) = transpose4(lo(0), lo(1), lo(2), lo(3));
            let (l40, l41, l42, l43) = transpose4(lo(4), lo(5), lo(6), lo(7));
            let (h00, h01, h02, h03) = transpose4(hi(0), hi(1), hi(2), hi(3));
            let (h40, h41, h42, h43) = transpose4(hi(4), hi(5), hi(6), hi(7));
            let d = |c: usize| bi.add((i + c) * 2 * NB_ELTS_V8);
            // columns i+0..i+4 come from the low halves
            _mm_storeu_ps(d(0), l00);
            _mm_storeu_ps(d(0).add(4), l40);
            _mm_storeu_ps(d(1), l01);
            _mm_storeu_ps(d(1).add(4), l41);
            _mm_storeu_ps(d(2), l02);
            _mm_storeu_ps(d(2).add(4), l42);
            _mm_storeu_ps(d(3), l03);
            _mm_storeu_ps(d(3).add(4), l43);
            // columns i+4..i+8 come from the high halves
            _mm_storeu_ps(d(4), h00);
            _mm_storeu_ps(d(4).add(4), h40);
            _mm_storeu_ps(d(5), h01);
            _mm_storeu_ps(d(5).add(4), h41);
            _mm_storeu_ps(d(6), h02);
            _mm_storeu_ps(d(6).add(4), h42);
            _mm_storeu_ps(d(7), h03);
            _mm_storeu_ps(d(7).add(4), h43);
        }
    }

    /// 9/7 horizontal interleave (fast path), one band. Transposes the tile row
    /// data — strided column loads (stride `width`) into the contiguous 8-wide
    /// `wavelet` slots. SSE (128-bit) so the compiler keeps xmm codegen instead
    /// of widening the strided load into an AVX-512 gather (which downclocks the
    /// core; the C reference stays at SSE). Pure data movement — byte-identical
    /// to the scalar interleave. The trailing `< 8` columns are covered by a
    /// final block that overlaps the previous one (re-copying identical values —
    /// idempotent), which keeps the whole band gather-free; bands narrower than
    /// 8 columns fall back to a fully-unrolled scalar copy. `alen` is `a`'s
    /// length in `f32`; it bounds the reads (checked in debug builds).
    /// Original: the fast path of `opj_v8dwt_interleave_h`
    /// (openjpeg/src/lib/openjp2/dwt.c).
    ///
    /// # Safety
    ///
    /// SSE must be available. Requires `x0 <= x1`; if `x0 < x1`, `a` must be
    /// valid for reads of `alen` floats with `(x1 - 1) + 7 * width < alen` (the
    /// largest index read), and `bi` must be valid for writes of 8 floats at
    /// `bi + c * 2 * NB_ELTS_V8` for every `c` in `x0..x1`, not overlapping `a`.
    #[target_feature(enable = "sse")]
    pub unsafe fn interleave_h_pass_sse(
        bi: *mut f32,
        a: *const f32,
        alen: usize,
        width: usize,
        x0: u32,
        x1: u32,
    ) {
        unsafe {
            let start = x0 as usize;
            let end = x1 as usize;
            // Largest index read is `(end - 1) + 7 * width` (see `# Safety`).
            debug_assert!(start <= end);
            debug_assert!(start == end || (end - 1) + 7 * width < alen);
            if end - start >= NB_ELTS_V8 {
                let mut i = start;
                while i + NB_ELTS_V8 <= end {
                    interleave_h_block(bi, a, i, width);
                    i += NB_ELTS_V8;
                }
                // Trailing columns: one final block ending at `end`, overlapping
                // the previous block. Re-copies some columns with identical
                // values (interleave is a pure copy), so it stays byte-exact and
                // avoids a strided scalar tail that LLVM would gather.
                if i < end {
                    interleave_h_block(bi, a, end - NB_ELTS_V8, width);
                }
            } else {
                // Band narrower than 8 columns (smallest resolutions): rare and
                // cheap. Fully-unrolled per-column scalar copy.
                for c in start..end {
                    let dst = bi.add(c * 2 * NB_ELTS_V8);
                    let s = a.add(c);
                    *dst = *s;
                    *dst.add(1) = *s.add(width);
                    *dst.add(2) = *s.add(2 * width);
                    *dst.add(3) = *s.add(3 * width);
                    *dst.add(4) = *s.add(4 * width);
                    *dst.add(5) = *s.add(5 * width);
                    *dst.add(6) = *s.add(6 * width);
                    *dst.add(7) = *s.add(7 * width);
                }
            }
        }
    }

    /// Horizontal inverse 5/3, top-most sample on an even coordinate (`cas0`),
    /// AVX-512 kernel. Bit-exact with `super::opj_idwt53_h_cas0_scalar`.
    /// Original: `opj_idwt53_h_cas0` (AVX512F path).
    ///
    /// # Safety
    ///
    /// AVX-512F must be available. Requires `len > 1`, the exact cas0 split
    /// `sn == (len + 1) / 2`, and `tmp.len() >= len`, `tiledp.len() >= len` (the
    /// kernel indexes both unchecked).
    #[target_feature(enable = "avx512f")]
    pub unsafe fn idwt53_h_cas0_avx512(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
        assert!(len > 1);
        let sn = sn as usize;
        let len = len as usize;
        // in_even = &tiledp[0]; in_odd = &tiledp[sn]
        let in_even = tiledp.as_ptr();
        let out = tmp.as_mut_ptr();
        unsafe {
            let in_odd = in_even.add(sn);
            let two = _mm512_set1_epi32(2);
            // even_m1 = [prev_even, even[0..14]]
            let permutevar_mask = _mm512_setr_epi32(
                0x10, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c,
                0x0d, 0x0e,
            );
            let store1_perm = _mm512_setr_epi64(0x00, 0x01, 0x08, 0x09, 0x02, 0x03, 0x0a, 0x0b);
            let store2_perm = _mm512_setr_epi64(0x04, 0x05, 0x0c, 0x0d, 0x06, 0x07, 0x0e, 0x0f);

            let mut prev_even = (*in_even).wrapping_sub((*in_odd).wrapping_add(1) >> 1);

            let simd_batch = (len - 2) / 32;
            let mut ie = 0usize; // in_even offset
            let mut io = 0usize; // in_odd offset
            let mut op = 0usize; // out offset

            for _ in 0..simd_batch {
                let lf = _mm512_loadu_si512(in_even.add(ie + 1) as *const __m512i);
                let hf1 = _mm512_loadu_si512(in_odd.add(io) as *const __m512i);
                let hf2 = _mm512_loadu_si512(in_odd.add(io + 1) as *const __m512i);

                // even[k] = in_even[ie+1+k] - ((in_odd[io+k] + in_odd[io+1+k] + 2) >> 2)
                let mut even = _mm512_add_epi32(hf1, hf2);
                even = _mm512_add_epi32(even, two);
                even = _mm512_srai_epi32(even, 2);
                even = _mm512_sub_epi32(lf, even);

                // Next batch's prev_even == even lane 15 (recomputed scalarly).
                let next_even = (*in_even.add(ie + 16)).wrapping_sub(
                    (*in_odd.add(io + 15))
                        .wrapping_add(*in_odd.add(io + 16))
                        .wrapping_add(2)
                        >> 2,
                );

                let duplicate = _mm512_set1_epi32(prev_even);
                let even_m1 = _mm512_permutex2var_epi32(even, permutevar_mask, duplicate);

                // odd[k] = in_odd[io+k] + ((even_m1[k] + even[k]) >> 1)
                let mut odd = _mm512_add_epi32(even_m1, even);
                odd = _mm512_srai_epi32(odd, 1);
                odd = _mm512_add_epi32(odd, hf1);

                let unpack1 = _mm512_unpacklo_epi32(even_m1, odd);
                let unpack2 = _mm512_unpackhi_epi32(even_m1, odd);
                let store1 = _mm512_permutex2var_epi64(unpack1, store1_perm, unpack2);
                let store2 = _mm512_permutex2var_epi64(unpack1, store2_perm, unpack2);

                _mm512_storeu_si512(out.add(op) as *mut __m512i, store1);
                _mm512_storeu_si512(out.add(op + 16) as *mut __m512i, store2);

                prev_even = next_even;
                op += 32;
                ie += 16;
                io += 16;
            }

            *out.add(op) = prev_even;
            let mut j = simd_batch * 32 + 1;
            while j < len - 2 {
                *out.add(op + 2) = (*in_even.add(ie + 1)).wrapping_sub(
                    (*in_odd.add(io))
                        .wrapping_add(*in_odd.add(io + 1))
                        .wrapping_add(2)
                        >> 2,
                );
                *out.add(op + 1) = (*in_odd.add(io))
                    .wrapping_add((*out.add(op)).wrapping_add(*out.add(op + 2)) >> 1);
                ie += 1;
                io += 1;
                op += 2;
                j += 2;
            }
            if len & 1 != 0 {
                *out.add(op + 2) =
                    (*in_even.add(ie + 1)).wrapping_sub((*in_odd.add(io)).wrapping_add(1) >> 1);
                *out.add(op + 1) = (*in_odd.add(io))
                    .wrapping_add((*out.add(op)).wrapping_add(*out.add(op + 2)) >> 1);
            } else {
                *out.add(op + 1) = (*in_odd.add(io)).wrapping_add(*out.add(op));
            }
        }
        tiledp[..len].copy_from_slice(&tmp[..len]);
    }

    /// Horizontal inverse 5/3, top-most sample on an even coordinate (`cas0`),
    /// AVX2 kernel. Bit-exact with `super::opj_idwt53_h_cas0_scalar`.
    /// Original: `opj_idwt53_h_cas0` (AVX2 path).
    ///
    /// # Safety
    ///
    /// AVX2 must be available. Same buffer requirements as
    /// [`idwt53_h_cas0_avx512`].
    #[target_feature(enable = "avx2")]
    pub unsafe fn idwt53_h_cas0_avx2(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
        assert!(len > 1);
        let sn = sn as usize;
        let len = len as usize;
        // in_even = &tiledp[0]; in_odd = &tiledp[sn]
        let in_even = tiledp.as_ptr();
        let out = tmp.as_mut_ptr();
        unsafe {
            let in_odd = in_even.add(sn);
            let two = _mm256_set1_epi32(2);
            // even_m1 = [prev_even, even[0..6]]
            let perm_move_right = _mm256_setr_epi32(0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06);

            let mut prev_even = (*in_even).wrapping_sub((*in_odd).wrapping_add(1) >> 1);

            let simd_batch = (len - 2) / 16;
            let mut ie = 0usize;
            let mut io = 0usize;
            let mut op = 0usize;

            for _ in 0..simd_batch {
                let lf = _mm256_loadu_si256(in_even.add(ie + 1) as *const __m256i);
                let hf1 = _mm256_loadu_si256(in_odd.add(io) as *const __m256i);
                let hf2 = _mm256_loadu_si256(in_odd.add(io + 1) as *const __m256i);

                let mut even = _mm256_add_epi32(hf1, hf2);
                even = _mm256_add_epi32(even, two);
                even = _mm256_srai_epi32(even, 2);
                even = _mm256_sub_epi32(lf, even);

                // Next batch's prev_even == even lane 7 (recomputed scalarly).
                let next_even = (*in_even.add(ie + 8)).wrapping_sub(
                    (*in_odd.add(io + 7))
                        .wrapping_add(*in_odd.add(io + 8))
                        .wrapping_add(2)
                        >> 2,
                );

                let mut even_m1 = _mm256_permutevar8x32_epi32(even, perm_move_right);
                even_m1 = _mm256_blend_epi32(even_m1, _mm256_set1_epi32(prev_even), 1 << 0);

                let mut odd = _mm256_add_epi32(even_m1, even);
                odd = _mm256_srai_epi32(odd, 1);
                odd = _mm256_add_epi32(odd, hf1);

                let unpack1 = _mm256_unpacklo_epi32(even_m1, odd);
                let unpack2 = _mm256_unpackhi_epi32(even_m1, odd);

                _mm_storeu_si128(out.add(op) as *mut __m128i, _mm256_castsi256_si128(unpack1));
                _mm_storeu_si128(
                    out.add(op + 4) as *mut __m128i,
                    _mm256_castsi256_si128(unpack2),
                );
                _mm_storeu_si128(
                    out.add(op + 8) as *mut __m128i,
                    _mm256_extracti128_si256(unpack1, 0x1),
                );
                _mm_storeu_si128(
                    out.add(op + 12) as *mut __m128i,
                    _mm256_extracti128_si256(unpack2, 0x1),
                );

                prev_even = next_even;
                op += 16;
                ie += 8;
                io += 8;
            }

            *out.add(op) = prev_even;
            let mut j = simd_batch * 16 + 1;
            while j < len - 2 {
                *out.add(op + 2) = (*in_even.add(ie + 1)).wrapping_sub(
                    (*in_odd.add(io))
                        .wrapping_add(*in_odd.add(io + 1))
                        .wrapping_add(2)
                        >> 2,
                );
                *out.add(op + 1) = (*in_odd.add(io))
                    .wrapping_add((*out.add(op)).wrapping_add(*out.add(op + 2)) >> 1);
                ie += 1;
                io += 1;
                op += 2;
                j += 2;
            }
            if len & 1 != 0 {
                *out.add(op + 2) =
                    (*in_even.add(ie + 1)).wrapping_sub((*in_odd.add(io)).wrapping_add(1) >> 1);
                *out.add(op + 1) = (*in_odd.add(io))
                    .wrapping_add((*out.add(op)).wrapping_add(*out.add(op + 2)) >> 1);
            } else {
                *out.add(op + 1) = (*in_odd.add(io)).wrapping_add(*out.add(op));
            }
        }
        tiledp[..len].copy_from_slice(&tmp[..len]);
    }
}

#[cfg(all(test, any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
mod simd_tests {
    use super::*;

    // Deterministic pseudo-random stream (LCG).
    fn lcg(seed: &mut u64) -> i32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 33) as i32
    }

    fn lcg_i(seed: &mut u64, range: i32) -> i32 {
        lcg(seed).rem_euclid(range) - range / 2
    }

    fn lcg_f(seed: &mut u64) -> f32 {
        lcg(seed) as f32 / 4096.0
    }

    // For a 5/3 vertical transform of `len` samples with the given `cas`, the
    // standard split into low (sn) / high (dn) counts.
    fn split(len: i32, cas: i32) -> (i32, i32) {
        if cas == 0 {
            ((len + 1) / 2, len / 2)
        } else {
            (len / 2, (len + 1) / 2)
        }
    }

    #[test]
    fn idwt53_v_cas0_mcols_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse2") {
            return;
        }
        let stride = PARALLEL_COLS_53 + 5; // non-trivial stride, > 8 columns
        for len in [2i32, 3, 4, 5, 6, 7, 8, 9, 16, 17, 33, 64, 65] {
            let (sn, _dn) = split(len, 0);
            let rows = (len as usize + 2) * stride + PARALLEL_COLS_53;
            let mut seed = 0xC0FFEE ^ (len as u64);
            let src: Vec<i32> = (0..rows).map(|_| lcg_i(&mut seed, 1 << 20)).collect();

            let mut a = src.clone();
            let mut b = src.clone();
            let mut tmp_a = vec![0i32; PARALLEL_COLS_53 * len as usize];
            let mut tmp_b = vec![0i32; PARALLEL_COLS_53 * len as usize];

            idwt53_v_cas0_mcols_scalar(&mut tmp_a, sn, len, &mut a, stride);
            unsafe {
                x86_simd::idwt53_v_cas0_mcols_sse2(&mut tmp_b, sn, len, b.as_mut_ptr(), stride);
            }
            assert_eq!(a, b, "cas0 len={len}");
        }
    }

    #[test]
    fn idwt53_v_cas1_mcols_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse2") {
            return;
        }
        let stride = PARALLEL_COLS_53 + 5;
        for len in [3i32, 4, 5, 6, 7, 8, 9, 16, 17, 33, 64, 65] {
            let (sn, _dn) = split(len, 1);
            let rows = (len as usize + 2) * stride + PARALLEL_COLS_53;
            let mut seed = 0xBADC0DE ^ (len as u64);
            let src: Vec<i32> = (0..rows).map(|_| lcg_i(&mut seed, 1 << 20)).collect();

            let mut a = src.clone();
            let mut b = src.clone();
            let mut tmp_a = vec![0i32; PARALLEL_COLS_53 * len as usize];
            let mut tmp_b = vec![0i32; PARALLEL_COLS_53 * len as usize];

            idwt53_v_cas1_mcols_scalar(&mut tmp_a, sn, len, &mut a, stride);
            unsafe {
                x86_simd::idwt53_v_cas1_mcols_sse2(&mut tmp_b, sn, len, b.as_mut_ptr(), stride);
            }
            assert_eq!(a, b, "cas1 len={len}");
        }
    }

    fn bits(w: &[V8]) -> Vec<u32> {
        w.iter()
            .flat_map(|v| v.f.iter().map(|x| x.to_bits()))
            .collect()
    }

    #[test]
    fn v8dwt_decode_step1_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        for n in [2usize, 3, 4, 8, 16, 33] {
            for (start, end) in [(0u32, n as u32), (1, n as u32), (0, (n as u32).min(1))] {
                if end > n as u32 {
                    continue;
                }
                let mut seed = 0x1357 ^ (n as u64) ^ ((start as u64) << 20) ^ ((end as u64) << 40);
                let total = 2 * n; // off=0, up to index 2*(end-1)
                let src: Vec<V8> = (0..total)
                    .map(|_| {
                        let mut f = [0f32; NB_ELTS_V8];
                        for x in &mut f {
                            *x = lcg_f(&mut seed);
                        }
                        V8 { f }
                    })
                    .collect();
                let c = lcg_f(&mut seed);
                let mut a = src.clone();
                let mut b = src.clone();
                opj_v8dwt_decode_step1_scalar(&mut a, 0, start, end, c);
                unsafe {
                    x86_simd::v8dwt_decode_step1_sse(&mut b, 0, start, end, c);
                }
                assert_eq!(bits(&a), bits(&b), "step1 n={n} start={start} end={end}");
            }
        }
    }

    #[test]
    fn v8dwt_decode_step2_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        // Cover: start==0 and start>0; m>=end (no tail) and m<end (doubling tail).
        for n in [3usize, 4, 5, 8, 16] {
            let cases: &[(usize, usize, u32, u32, u32)] = &[
                // (l_off, w_off, start, end, m)
                (0, 2, 0, n as u32, n as u32),
                (0, 2, 0, n as u32, (n as u32).saturating_sub(1)),
                (0, 2, 1, n as u32, n as u32),
                (1, 1, 0, (n as u32).saturating_sub(1), n as u32),
                (1, 3, 2, n as u32, n as u32),
            ];
            for &(l_off, w_off, start, end, m) in cases {
                // Buffer must cover the largest V8 index touched:
                // fw reaches w_off + 2*end (writes fw-1). Size generously.
                let total = w_off + 2 * end as usize + 4;
                let mut seed = 0x2468
                    ^ (n as u64)
                    ^ ((w_off as u64) << 8)
                    ^ ((start as u64) << 24)
                    ^ ((end as u64) << 36)
                    ^ ((m as u64) << 48);
                let src: Vec<V8> = (0..total)
                    .map(|_| {
                        let mut f = [0f32; NB_ELTS_V8];
                        for x in &mut f {
                            *x = lcg_f(&mut seed);
                        }
                        V8 { f }
                    })
                    .collect();
                let c = lcg_f(&mut seed);
                let mut a = src.clone();
                let mut b = src.clone();
                opj_v8dwt_decode_step2_scalar(&mut a, l_off, w_off, start, end, m, c);
                unsafe {
                    x86_simd::v8dwt_decode_step2_sse(&mut b, l_off, w_off, start, end, m, c);
                }
                assert_eq!(
                    bits(&a),
                    bits(&b),
                    "step2 n={n} l={l_off} w={w_off} start={start} end={end} m={m}"
                );
            }
        }
    }

    // Lengths spanning small/odd/even and the AVX2 (16) / AVX-512 (32) vector +
    // tail boundaries.
    const H_CAS0_LENS: [i32; 18] = [
        2, 3, 4, 5, 7, 8, 15, 16, 17, 31, 32, 33, 64, 65, 127, 128, 129, 200,
    ];

    // Build a deterministic tiledp buffer for a cas0 horizontal transform of
    // `len` samples: sn even samples followed by dn odd samples.
    fn h_cas0_input(len: i32, seed0: u64) -> (i32, Vec<i32>) {
        let sn = (len + 1) / 2; // cas0 split
        let dn = len / 2;
        let mut seed = seed0 ^ (len as u64);
        let buf: Vec<i32> = (0..(sn + dn) as usize)
            .map(|_| lcg_i(&mut seed, 1 << 20))
            .collect();
        (sn, buf)
    }

    #[test]
    fn idwt53_h_cas0_avx512_matches_scalar() {
        if !std::is_x86_feature_detected!("avx512f") {
            return;
        }
        for &len in &H_CAS0_LENS {
            let (sn, src) = h_cas0_input(len, 0xA5A5_1234);
            let mut a = src.clone();
            let mut b = src.clone();
            let mut tmp_a = vec![0i32; len as usize];
            let mut tmp_b = vec![0i32; len as usize];
            opj_idwt53_h_cas0_scalar(&mut tmp_a, sn, len, &mut a);
            unsafe {
                x86_simd::idwt53_h_cas0_avx512(&mut tmp_b, sn, len, &mut b);
            }
            assert_eq!(a, b, "avx512 h_cas0 len={len}");
        }
    }

    #[test]
    fn idwt53_h_cas0_avx2_matches_scalar() {
        if !std::is_x86_feature_detected!("avx2") {
            return;
        }
        for &len in &H_CAS0_LENS {
            let (sn, src) = h_cas0_input(len, 0x5A5A_9876);
            let mut a = src.clone();
            let mut b = src.clone();
            let mut tmp_a = vec![0i32; len as usize];
            let mut tmp_b = vec![0i32; len as usize];
            opj_idwt53_h_cas0_scalar(&mut tmp_a, sn, len, &mut a);
            unsafe {
                x86_simd::idwt53_h_cas0_avx2(&mut tmp_b, sn, len, &mut b);
            }
            assert_eq!(a, b, "avx2 h_cas0 len={len}");
        }
    }

    #[test]
    fn interleave_h_pass_sse_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        // width = row stride; x1 = band width (columns), always <= width.
        for width in [8usize, 13, 64] {
            for x1u in [1usize, 3, 7, 8, 9, 15, 16, 17, 40] {
                if x1u > width {
                    continue;
                }
                let x0 = 0u32;
                let x1 = x1u as u32;
                let alen = x1u + 8 * width; // covers every strided read
                let mut seed = 0x1234u64 ^ ((width as u64) << 8) ^ x1u as u64;
                let a: Vec<f32> = (0..alen).map(|_| lcg_f(&mut seed)).collect();
                let bufn = x1u * 2 * NB_ELTS_V8 + NB_ELTS_V8;
                let mut bi_scalar = vec![f32::NAN; bufn];
                let mut bi_sse = vec![f32::NAN; bufn];
                for i in x0 as usize..x1u {
                    let dst = i * 2 * NB_ELTS_V8;
                    let mut j = i;
                    for k in 0..NB_ELTS_V8 {
                        bi_scalar[dst + k] = a[j];
                        j += width;
                    }
                }
                unsafe {
                    x86_simd::interleave_h_pass_sse(
                        bi_sse.as_mut_ptr(),
                        a.as_ptr(),
                        alen,
                        width,
                        x0,
                        x1,
                    );
                }
                for i in x0 as usize..x1u {
                    let dst = i * 2 * NB_ELTS_V8;
                    assert_eq!(
                        bi_scalar[dst..dst + NB_ELTS_V8],
                        bi_sse[dst..dst + NB_ELTS_V8],
                        "interleave width={width} x1={x1u} col={i}"
                    );
                }
            }
        }
    }

    #[test]
    fn deinterleave_h_writeback_sse_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        // w = row stride; rw = columns written, always <= w (so k+lane*w is unique).
        for w in [8usize, 13, 64] {
            for rw in [1usize, 3, 4, 7, 8, 9, 16, 17, 40] {
                if rw > w {
                    continue;
                }
                let mut seed = 0x99u64 ^ ((w as u64) << 8) ^ rw as u64;
                let wav: Vec<V8> = (0..rw)
                    .map(|_| {
                        let mut f = [0f32; NB_ELTS_V8];
                        for x in f.iter_mut() {
                            *x = lcg_f(&mut seed);
                        }
                        V8 { f }
                    })
                    .collect();
                let ajlen = 7 * w + rw + NB_ELTS_V8;
                let mut aj_scalar = vec![f32::NAN; ajlen];
                let mut aj_sse = vec![f32::NAN; ajlen];
                for k in 0..rw {
                    for lane in 0..NB_ELTS_V8 {
                        aj_scalar[k + lane * w] = wav[k].f[lane];
                    }
                }
                unsafe {
                    x86_simd::deinterleave_h_writeback_sse(
                        aj_sse.as_mut_ptr(),
                        wav.as_ptr(),
                        rw,
                        w,
                    );
                }
                for k in 0..rw {
                    for lane in 0..NB_ELTS_V8 {
                        let idx = k + lane * w;
                        assert_eq!(
                            aj_scalar[idx], aj_sse[idx],
                            "writeback w={w} rw={rw} k={k} lane={lane}"
                        );
                    }
                }
            }
        }
    }
}

/// Randomized SIMD-vs-scalar differential tests with guard bands: every kernel
/// runs on buffers that are exactly as large as its contract requires, embedded
/// at a random offset in a larger sentinel-filled allocation, and the WHOLE
/// allocation (guards included) is compared with the scalar reference. A kernel
/// that reads or writes one element too far (or too early) changes either the
/// result or a guard element, so off-by-ones are caught natively (Miri cannot
/// run the intrinsics).
#[cfg(all(test, any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
mod simd_guard_tests {
    use super::*;

    // Wider than any vector store (AVX-512: 16 lanes, two stores per batch)
    // and than a row stride in the column tests.
    const GUARD: usize = 64;
    const SENT_I: i32 = 0x5EED_5EED;
    const SENT_F: f32 = -12345.678;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as u32
        }
        /// Uniform in `lo..=hi`.
        fn range(&mut self, lo: usize, hi: usize) -> usize {
            lo + (self.next() as usize) % (hi - lo + 1)
        }
        fn coef(&mut self) -> i32 {
            (self.next() % (1 << 20)) as i32 - (1 << 19)
        }
        fn f(&mut self) -> f32 {
            self.coef() as f32 / 1024.0
        }
        fn v8(&mut self) -> V8 {
            let mut f = [0f32; NB_ELTS_V8];
            for x in &mut f {
                *x = self.f();
            }
            V8 { f }
        }
    }

    fn v8_sent() -> V8 {
        V8 {
            f: [SENT_F; NB_ELTS_V8],
        }
    }

    fn bits(w: &[V8]) -> Vec<u32> {
        w.iter()
            .flat_map(|v| v.f.iter().map(|x| x.to_bits()))
            .collect()
    }

    fn fbits(w: &[f32]) -> Vec<u32> {
        w.iter().map(|x| x.to_bits()).collect()
    }

    /// `pre` sentinels, `n` random values, `GUARD` sentinels.
    fn guarded_i32(rng: &mut Rng, pre: usize, n: usize) -> Vec<i32> {
        let mut v = vec![SENT_I; pre + n + GUARD];
        for x in &mut v[pre..pre + n] {
            *x = rng.coef();
        }
        v
    }

    /// Lengths 0..=67 plus the AVX2 (16) / AVX-512 (32) batch boundaries of
    /// longer rows.
    fn lens() -> impl Iterator<Item = usize> {
        (0..=67).chain([95, 96, 97, 98, 127, 128, 129, 130])
    }

    type HKernel = unsafe fn(&mut [i32], i32, i32, &mut [i32]);

    fn check_h_cas0(kernel: HKernel, name: &str) {
        let mut rng = Rng(0x0DD_BA11 ^ name.len() as u64);
        for len in lens().filter(|&l| l > 1) {
            let sn = len.div_ceil(2);
            for _ in 0..4 {
                let (pt, pd) = (rng.range(0, 3), rng.range(0, 3));
                let tile0 = guarded_i32(&mut rng, pd, len);
                let tmp0 = guarded_i32(&mut rng, pt, len);
                let (mut ta, mut tb) = (tile0.clone(), tile0);
                let (mut ma, mut mb) = (tmp0.clone(), tmp0);
                opj_idwt53_h_cas0_scalar(
                    &mut ma[pt..pt + len],
                    sn as i32,
                    len as i32,
                    &mut ta[pd..pd + len],
                );
                // SAFETY: feature checked by the caller; exact cas0 split and
                // buffers of exactly `len` elements.
                unsafe {
                    kernel(
                        &mut mb[pt..pt + len],
                        sn as i32,
                        len as i32,
                        &mut tb[pd..pd + len],
                    )
                };
                assert_eq!(ta, tb, "{name} tile len={len} pre={pd}");
                assert_eq!(ma, mb, "{name} tmp len={len} pre={pt}");
            }
        }
    }

    #[test]
    fn guarded_idwt53_h_cas0_avx512() {
        if std::is_x86_feature_detected!("avx512f") {
            check_h_cas0(x86_simd::idwt53_h_cas0_avx512, "avx512");
        }
    }

    #[test]
    fn guarded_idwt53_h_cas0_avx2() {
        if std::is_x86_feature_detected!("avx2") {
            check_h_cas0(x86_simd::idwt53_h_cas0_avx2, "avx2");
        }
    }

    /// The `opj_idwt53_h` dispatcher (whatever kernel it picks) against the
    /// scalar references, for both parities and every small length.
    #[test]
    fn guarded_idwt53_h_dispatch() {
        let mut rng = Rng(0xD15_9A7C);
        for len in lens() {
            for cas in 0..2 {
                let sn = if cas == 0 { len.div_ceil(2) } else { len / 2 };
                let pd = rng.range(0, 3);
                let tile0 = guarded_i32(&mut rng, pd, len);
                let mut ta = tile0.clone();
                let mut tb = tile0;
                let mut dwt = DwtLocal {
                    mem_storage: vec![0; len],
                    sn: sn as i32,
                    dn: (len - sn) as i32,
                    cas,
                };
                opj_idwt53_h(&mut dwt, &mut tb[pd..pd + len]);
                let mut mem = vec![0; len];
                let row = &mut ta[pd..pd + len];
                if cas == 0 {
                    if len > 1 {
                        opj_idwt53_h_cas0_scalar(&mut mem, sn as i32, len as i32, row);
                    }
                } else if len == 1 {
                    row[0] /= 2;
                } else if len == 2 {
                    let (e, o) = (row[sn], row[0]);
                    row[1] = o.wrapping_sub(e.wrapping_add(1) >> 1);
                    row[0] = e.wrapping_add(row[1]);
                } else if len > 2 {
                    opj_idwt53_h_cas1(&mut mem, sn as i32, len as i32, row);
                }
                assert_eq!(ta, tb, "dispatch len={len} cas={cas}");
            }
        }
    }

    #[test]
    fn guarded_idwt53_v_mcols_sse2() {
        if !std::is_x86_feature_detected!("sse2") {
            return;
        }
        let mut rng = Rng(0x5EE2_C015);
        for cas in 0..2usize {
            for len in lens().filter(|&l| l > 1 + cas) {
                let sn = if cas == 0 { len.div_ceil(2) } else { len / 2 };
                for _ in 0..3 {
                    let stride = PARALLEL_COLS_53 + rng.range(0, 9);
                    let (pd, pt) = (rng.range(0, 3), rng.range(0, 3));
                    // Exactly `len` rows of 8 columns; everything else in the
                    // buffer (the gaps between rows too) must stay untouched.
                    let span = (len - 1) * stride + PARALLEL_COLS_53;
                    let mut tile0 = guarded_i32(&mut rng, pd, span);
                    for (i, x) in tile0[pd..pd + span].iter_mut().enumerate() {
                        if i % stride >= PARALLEL_COLS_53 {
                            *x = SENT_I;
                        }
                    }
                    // A distinct scratch sentinel, so that copying a scratch
                    // guard into a tile guard is visible too.
                    let mut tmp0 = guarded_i32(&mut rng, pt, PARALLEL_COLS_53 * len);
                    for (i, x) in tmp0.iter_mut().enumerate() {
                        if i < pt || i >= pt + PARALLEL_COLS_53 * len {
                            *x = !SENT_I;
                        }
                    }
                    let (mut ta, mut tb) = (tile0.clone(), tile0);
                    let (mut ma, mut mb) = (tmp0.clone(), tmp0);
                    let tmp_a = &mut ma[pt..pt + PARALLEL_COLS_53 * len];
                    let tile_a = &mut ta[pd..pd + span];
                    if cas == 0 {
                        idwt53_v_cas0_mcols_scalar(tmp_a, sn as i32, len as i32, tile_a, stride);
                    } else {
                        idwt53_v_cas1_mcols_scalar(tmp_a, sn as i32, len as i32, tile_a, stride);
                    }
                    let tmp_b = &mut mb[pt..pt + PARALLEL_COLS_53 * len];
                    let base = tb[pd..pd + span].as_mut_ptr();
                    // SAFETY: sse2 detected; exact split, `len` rows of 8
                    // columns at `stride` inside `tb`, scratch of `8 * len`.
                    unsafe {
                        if cas == 0 {
                            x86_simd::idwt53_v_cas0_mcols_sse2(
                                tmp_b, sn as i32, len as i32, base, stride,
                            );
                        } else {
                            x86_simd::idwt53_v_cas1_mcols_sse2(
                                tmp_b, sn as i32, len as i32, base, stride,
                            );
                        }
                    }
                    // The scratch layouts differ (per-column vs interleaved
                    // 8-wide), so only the guards of the scratch are compared.
                    assert!(mb[..pt]
                        .iter()
                        .chain(&mb[pt + PARALLEL_COLS_53 * len..])
                        .all(|&x| x == !SENT_I));
                    assert_eq!(ta, tb, "v mcols cas={cas} len={len} stride={stride}");
                }
            }
        }
    }

    #[test]
    fn guarded_v8dwt_decode_step1_sse() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        let mut rng = Rng(0x57E9_0001);
        for n in 1..=67usize {
            for _ in 0..6 {
                let off = rng.range(0, 1.min(n - 1));
                // Largest valid end: off + 2 * (end - 1) < n.
                let max_end = (n - 1 - off) / 2 + 1;
                let end = rng.range(0, max_end);
                let start = rng.range(0, end);
                let pre = rng.range(0, 2);
                let mut w0 = vec![v8_sent(); pre + n + GUARD];
                for v in &mut w0[pre..pre + n] {
                    *v = rng.v8();
                }
                let c = rng.f();
                let (mut a, mut b) = (w0.clone(), w0);
                opj_v8dwt_decode_step1_scalar(
                    &mut a[pre..pre + n],
                    off,
                    start as u32,
                    end as u32,
                    c,
                );
                // SAFETY: sse detected; `off + 2 * (end - 1) < n`.
                unsafe {
                    x86_simd::v8dwt_decode_step1_sse(
                        &mut b[pre..pre + n],
                        off,
                        start as u32,
                        end as u32,
                        c,
                    )
                };
                assert_eq!(bits(&a), bits(&b), "step1 n={n} off={off} {start}..{end}");
            }
        }
    }

    #[test]
    fn guarded_v8dwt_decode_step2_sse() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        let mut rng = Rng(0x57E9_0002);
        // The four lifting calls of `opj_v8dwt_decode` on every 1-D geometry
        // (len, cas), with the full window and random sub-windows, on a line of
        // exactly `len` V8s.
        for len in 2..=67usize {
            for cas in 0..2usize {
                let sn = if cas == 0 { len.div_ceil(2) } else { len / 2 };
                let dn = len - sn;
                let (a, b) = if cas == 0 { (0usize, 1usize) } else { (1, 0) };
                let calls = [
                    (b, a + 1, sn, (sn as i32).min(dn as i32 - a as i32)),
                    (a, b + 1, dn, (dn as i32).min(sn as i32 - b as i32)),
                ];
                for &(l_off, w_off, nwin, m) in &calls {
                    let m = m as u32;
                    for trial in 0..6 {
                        let (start, end) = if trial == 0 {
                            (0, nwin)
                        } else {
                            let e = rng.range(0, nwin);
                            (rng.range(0, e), e)
                        };
                        if start == end {
                            // The dispatcher's early return: nothing in the
                            // line may change (and it must not panic).
                            let mut line: Vec<V8> = (0..len).map(|_| rng.v8()).collect();
                            let before = bits(&line);
                            let c = rng.f();
                            opj_v8dwt_decode_step2(
                                &mut line,
                                l_off,
                                w_off,
                                start as u32,
                                end as u32,
                                m,
                                c,
                            );
                            assert_eq!(before, bits(&line));
                            continue;
                        }
                        let need = opj_v8dwt_decode_step2_extent(
                            l_off,
                            w_off,
                            start as u32,
                            end as u32,
                            m,
                        );
                        // Consistent geometry never needs the skip path.
                        assert!(
                            matches!(need, Some(n) if n <= len),
                            "extent len={len} cas={cas} {start}..{end} m={m}: {need:?}"
                        );
                        let pre = rng.range(0, 2);
                        let mut w0 = vec![v8_sent(); pre + len + GUARD];
                        for v in &mut w0[pre..pre + len] {
                            *v = rng.v8();
                        }
                        let c = rng.f();
                        let (mut x, mut y) = (w0.clone(), w0);
                        opj_v8dwt_decode_step2_scalar(
                            &mut x[pre..pre + len],
                            l_off,
                            w_off,
                            start as u32,
                            end as u32,
                            m,
                            c,
                        );
                        // SAFETY: sse detected; extent checked above.
                        unsafe {
                            x86_simd::v8dwt_decode_step2_sse(
                                &mut y[pre..pre + len],
                                l_off,
                                w_off,
                                start as u32,
                                end as u32,
                                m,
                                c,
                            )
                        };
                        assert_eq!(
                            bits(&x),
                            bits(&y),
                            "step2 len={len} cas={cas} l={l_off} w={w_off} {start}..{end} m={m}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn guarded_interleave_h_pass_sse() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        let mut rng = Rng(0x1A7E_41EA);
        for width in 1..=67usize {
            for _ in 0..6 {
                let x1 = rng.range(1, width);
                let x0 = rng.range(0, x1 - 1);
                let parity = rng.range(0, 1);
                // `a`: exactly up to the largest index read.
                let alen = (x1 - 1) + 7 * width + 1;
                let pa = rng.range(0, 3);
                let mut abuf = vec![SENT_F; pa + alen + GUARD];
                for x in &mut abuf[pa..pa + alen] {
                    *x = rng.f();
                }
                let a = &abuf[pa..pa + alen];
                // Wavelet slots up to `parity + 2 * (x1 - 1)`.
                let nslots = parity + 2 * (x1 - 1) + 1;
                let pw = rng.range(0, 2);
                let w0 = vec![v8_sent(); pw + nslots + GUARD / 2];
                let (mut ws, mut wv) = (w0.clone(), w0);
                for i in x0..x1 {
                    for k in 0..NB_ELTS_V8 {
                        ws[pw + parity + 2 * i].f[k] = a[i + k * width];
                    }
                }
                // SAFETY: sse detected; reads `a[..alen]`, writes slots
                // `parity + 2 * c`, `c < x1`, inside `wv[pw..pw + nslots]`.
                unsafe {
                    let bi = v8_as_f32_mut(&mut wv[pw..pw + nslots])
                        .as_mut_ptr()
                        .add(parity * NB_ELTS_V8);
                    x86_simd::interleave_h_pass_sse(
                        bi,
                        a.as_ptr(),
                        alen,
                        width,
                        x0 as u32,
                        x1 as u32,
                    );
                }
                assert_eq!(
                    bits(&ws),
                    bits(&wv),
                    "interleave w={width} {x0}..{x1} p={parity}"
                );
            }
        }
    }

    #[test]
    fn guarded_deinterleave_h_writeback_sse() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        let mut rng = Rng(0xDE1A_7E9B);
        for rw in 0..=67usize {
            for _ in 0..4 {
                let w = rw.max(1) + rng.range(0, 3);
                let wav: Vec<V8> = (0..rw).map(|_| rng.v8()).collect();
                let span = 7 * w + rw;
                let pa = rng.range(0, 3);
                let mut aj0 = vec![SENT_F; pa + span + GUARD];
                for x in &mut aj0[pa..pa + span] {
                    *x = rng.f();
                }
                let (mut s, mut v) = (aj0.clone(), aj0);
                for (k, wv) in wav.iter().enumerate() {
                    for lane in 0..NB_ELTS_V8 {
                        s[pa + k + lane * w] = wv.f[lane];
                    }
                }
                // SAFETY: sse detected; `7 * w + rw` floats from `aj`, `rw`
                // V8s of `wav`, disjoint allocations.
                unsafe {
                    x86_simd::deinterleave_h_writeback_sse(
                        v[pa..].as_mut_ptr(),
                        wav.as_ptr(),
                        rw,
                        w,
                    )
                };
                assert_eq!(fbits(&s), fbits(&v), "writeback rw={rw} w={w}");
            }
        }
    }
}

/// Regression tests for the hardened transform drivers. Geometries are tiny so
/// the module also runs under Miri (which takes the scalar paths).
#[cfg(test)]
mod hardening_tests {
    use super::*;

    fn lcg(seed: &mut u64) -> i32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 33) as i32
    }

    /// Tile component of `w` x `h` samples at (`x0`, `y0`) with `numres`
    /// resolutions computed by ceil-division, as tcd does.
    fn tilec(x0: i32, y0: i32, w: i32, h: i32, numres: u32, seed: u64) -> tcd::opj_tcd_tilecomp {
        let (x1, y1) = (x0 + w, y0 + h);
        let mut resolutions_storage = vec![tcd::opj_tcd_resolution::default(); numres as usize];
        for (i, res) in resolutions_storage.iter_mut().enumerate() {
            let l = numres - 1 - i as u32;
            let cd = |v: i32| (i64::from(v) + (1i64 << l) - 1) >> l;
            res.x0 = cd(x0);
            res.y0 = cd(y0);
            res.x1 = cd(x1);
            res.y1 = cd(y1);
        }
        let mut s = seed;
        let mut t = tcd::opj_tcd_tilecomp {
            x0: i64::from(x0),
            y0: i64::from(y0),
            x1: i64::from(x1),
            y1: i64::from(y1),
            numresolutions: numres,
            minimum_num_resolutions: numres,
            data_storage: (0..(w * h) as usize)
                .map(|_| (lcg(&mut s) % 512) - 256)
                .collect(),
            resolutions_storage,
            ..Default::default()
        };
        t.data = t.data_storage.as_mut_ptr();
        t
    }

    fn pool(n: usize) -> Box<thread::RustThreadPool> {
        thread::opj_thread_pool_create(n).expect("pool")
    }

    // (x0, y0, w, h, numres): 1xN, Nx1, 1x1, odd sizes and odd offsets.
    const GEOMS: &[(i32, i32, i32, i32, u32)] = &[
        (0, 0, 1, 1, 1),
        (0, 0, 1, 1, 3),
        (1, 1, 1, 1, 2),
        (0, 0, 1, 7, 3),
        (1, 0, 7, 1, 3),
        (3, 5, 2, 9, 4),
        (1, 1, 5, 3, 3),
        (0, 1, 9, 9, 4),
        (7, 3, 13, 6, 5),
        (2, 3, 17, 19, 3),
    ];

    #[test]
    fn rev53_round_trip_edge_geometries() {
        for &(x0, y0, w, h, nr) in GEOMS {
            let mut t = tilec(x0, y0, w, h, nr, 7 + w as u64);
            let orig = t.data_storage.clone();
            opj_dwt_encode(None, &mut t).unwrap();
            opj_dwt_decode_tile(None, &mut t, nr).unwrap();
            assert_eq!(t.data_storage, orig, "geom {x0},{y0} {w}x{h} nr={nr}");
        }
    }

    #[test]
    fn rev53_threaded_matches_single() {
        let mut tp = pool(3);
        let tpp = Some(NonNull::from(tp.as_mut()));
        for &(x0, y0, w, h, nr) in &[(2, 3, 17, 19, 3), (1, 0, 16, 2, 2), (0, 1, 3, 18, 2)] {
            let mut a = tilec(x0, y0, w, h, nr, 11);
            let mut b = a.clone();
            b.data = b.data_storage.as_mut_ptr();
            opj_dwt_encode(None, &mut a).unwrap();
            opj_dwt_encode(tpp, &mut b).unwrap();
            assert_eq!(a.data_storage, b.data_storage, "encode {w}x{h}");
            opj_dwt_decode_tile(None, &mut a, nr).unwrap();
            opj_dwt_decode_tile(tpp, &mut b, nr).unwrap();
            assert_eq!(a.data_storage, b.data_storage, "decode {w}x{h}");
        }
    }

    fn as_f32(t: &mut tcd::opj_tcd_tilecomp) {
        for v in &mut t.data_storage {
            *v = (*v as f32).to_bits() as i32;
        }
    }

    #[test]
    fn irr97_round_trip_and_threading() {
        let mut tp = pool(4);
        let tpp = Some(NonNull::from(tp.as_mut()));
        for &(x0, y0, w, h, nr) in GEOMS.iter().chain(&[(1, 2, 17, 17, 2)]) {
            let mut a = tilec(x0, y0, w, h, nr, 5);
            let orig: Vec<f32> = a.data_storage.iter().map(|&v| v as f32).collect();
            as_f32(&mut a);
            opj_dwt_encode_real(None, &mut a).unwrap();
            let mut b = a.clone();
            b.data = b.data_storage.as_mut_ptr();
            opj_dwt_decode_tile_97(None, &mut a, nr).unwrap();
            opj_dwt_decode_tile_97(tpp, &mut b, nr).unwrap();
            assert_eq!(a.data_storage, b.data_storage, "threaded 9/7 {w}x{h}");
            // OpenJPEG's 9/7 pair is not normalised for an exact round trip
            // (high bands come back x2, compensated by the quantiser), so only
            // check that the transform stayed finite and in range.
            let max = orig.iter().fold(0f32, |m, v| m.max(v.abs()));
            for &got in &a.data_storage {
                let got = f32::from_bits(got as u32);
                assert!(
                    got.is_finite() && got.abs() < 64.0 * (max + 1.0),
                    "9/7 {w}x{h}"
                );
            }
        }
    }

    #[test]
    fn threaded_forward_and_inverse_match_single() {
        // 2 workers: the 9/7 column pass still splits into 2 jobs (C's
        // `max(n / 2, 2)`); sizes cross the 2 * 8 row/column thresholds with
        // odd origins so the job splits have uneven tails.
        let mut tp = pool(2);
        let tpp = Some(NonNull::from(tp.as_mut()));
        for &(x0, y0, w, h, nr) in &[(1, 2, 33, 18, 3), (0, 1, 16, 16, 2), (3, 0, 17, 2, 2)] {
            let mut a = tilec(x0, y0, w, h, nr, 21);
            let mut b = a.clone();
            b.data = b.data_storage.as_mut_ptr();
            opj_dwt_encode(None, &mut a).unwrap();
            opj_dwt_encode(tpp, &mut b).unwrap();
            assert_eq!(a.data_storage, b.data_storage, "fwd 5/3 {w}x{h}");

            let mut a = tilec(x0, y0, w, h, nr, 22);
            as_f32(&mut a);
            let mut b = a.clone();
            b.data = b.data_storage.as_mut_ptr();
            opj_dwt_encode_real(None, &mut a).unwrap();
            opj_dwt_encode_real(tpp, &mut b).unwrap();
            assert_eq!(a.data_storage, b.data_storage, "fwd 9/7 {w}x{h}");
            opj_dwt_decode_tile_97(None, &mut a, nr).unwrap();
            opj_dwt_decode_tile_97(tpp, &mut b, nr).unwrap();
            assert_eq!(a.data_storage, b.data_storage, "inv 9/7 {w}x{h}");
        }
    }

    #[test]
    fn inconsistent_geometry_is_an_error() {
        // numres out of range.
        let mut t = tilec(0, 0, 4, 4, 2, 1);
        assert!(opj_dwt_decode_tile(None, &mut t, 0).is_err());
        assert!(opj_dwt_decode_tile(None, &mut t, 3).is_err());
        assert!(opj_dwt_decode_tile_97(None, &mut t, 3).is_err());
        assert!(opj_dwt_decode_partial_tile(&mut t, 0).is_err());
        assert!(opj_dwt_decode_partial_97(&mut t, 3).is_err());
        // minimum_num_resolutions == 0.
        let mut t = tilec(0, 0, 4, 4, 2, 1);
        t.minimum_num_resolutions = 0;
        assert!(opj_dwt_decode_tile(None, &mut t, 2).is_err());
        // Sample buffer too small for the decoded resolution.
        let mut t = tilec(0, 0, 4, 4, 2, 1);
        t.data_storage.truncate(10);
        t.data = t.data_storage.as_mut_ptr();
        assert!(opj_dwt_decode_tile(None, &mut t, 2).is_err());
        assert!(opj_dwt_decode_tile_97(None, &mut t, 2).is_err());
        assert!(opj_dwt_encode(None, &mut t).is_err());
        // Level sizes inconsistent with the previous resolution.
        let mut t = tilec(0, 0, 8, 8, 3, 1);
        t.resolutions_storage[1].x1 += 1;
        assert!(opj_dwt_decode_tile(None, &mut t, 3).is_err());
        assert!(opj_dwt_encode_real(None, &mut t).is_err());
        // Negative origin / inverted bounds.
        let mut t = tilec(0, 0, 8, 8, 2, 1);
        t.resolutions_storage[0].x1 = -1;
        assert!(opj_dwt_decode_tile(None, &mut t, 2).is_err());
        // Level wider than the row stride.
        let mut t = tilec(0, 0, 8, 8, 3, 1);
        t.minimum_num_resolutions = 2;
        assert!(opj_dwt_decode_tile(None, &mut t, 3).is_err());
        // Encode with zero resolutions.
        let mut t = tilec(0, 0, 4, 4, 1, 1);
        t.numresolutions = 0;
        assert!(opj_dwt_encode(None, &mut t).is_err());
        // Null data.
        let mut t = tilec(0, 0, 4, 4, 2, 1);
        t.data = core::ptr::null_mut();
        assert!(opj_dwt_decode_tile(None, &mut t, 2).is_err());
    }

    #[test]
    fn partial_decode_without_codeblocks() {
        // No code-blocks: the window decodes to zeros (exercises the window
        // arithmetic and the empty / null `data_win` handling).
        for &(x0, y0, w, h, nr) in GEOMS {
            for irr in [false, true] {
                let mut t = tilec(x0, y0, w, h, nr, 3);
                t.win_x0 = x0 as u32;
                t.win_y0 = y0 as u32;
                t.win_x1 = (x0 + w) as u32;
                t.win_y1 = (y0 + h) as u32;
                let top = &mut t.resolutions_storage[nr as usize - 1];
                top.win_x0 = x0 as u32;
                top.win_y0 = y0 as u32;
                top.win_x1 = (x0 + w) as u32;
                top.win_y1 = (y0 + h) as u32;
                t.data_win_storage = vec![1; (w * h) as usize];
                t.data_win = t.data_win_storage.as_mut_ptr();
                let r = if irr {
                    opj_dwt_decode_partial_97(&mut t, nr)
                } else {
                    opj_dwt_decode_partial_tile(&mut t, nr)
                };
                r.unwrap();
                assert!(t.data_win_storage.iter().all(|&v| v == 0));

                // Empty window with a null data_win is fine...
                let top = &mut t.resolutions_storage[nr as usize - 1];
                top.win_x1 = top.win_x0;
                t.data_win_storage.clear();
                t.data_win = core::ptr::null_mut();
                assert!(opj_dwt_decode_partial_tile(&mut t, nr).is_ok());
                // ...but a non-empty one is an error, not a null dereference.
                let top = &mut t.resolutions_storage[nr as usize - 1];
                top.win_x1 = top.win_x0 + 1;
                assert!(opj_dwt_decode_partial_97(&mut t, nr).is_err());
            }
        }
    }

    #[test]
    fn idwt53_extreme_coefficients_do_not_panic() {
        // Wrapping arithmetic: corrupt coefficients must not overflow-panic in
        // debug builds (C wraps in practice).
        let mut t = tilec(1, 1, 9, 9, 3, 1);
        for (i, v) in t.data_storage.iter_mut().enumerate() {
            *v = if i % 2 == 0 { i32::MAX } else { i32::MIN };
        }
        opj_dwt_decode_tile(None, &mut t, 3).unwrap();
    }

    #[test]
    fn idwt53_extreme_coefficients_simd_widths_do_not_panic() {
        // Even origin and rows long enough for the AVX2/AVX-512 horizontal
        // kernels (and the SSE2 vertical one), whose scalar head/tail parts
        // must wrap like the vector lanes.
        for w in [2, 3, 18, 19, 34, 35, 67] {
            let mut t = tilec(0, 0, w, 9, 2, 1);
            for (i, v) in t.data_storage.iter_mut().enumerate() {
                *v = if i % 3 == 0 { i32::MAX } else { i32::MIN };
            }
            opj_dwt_decode_tile(None, &mut t, 2).unwrap();
        }
    }

    #[test]
    fn fdwt53_extreme_samples_do_not_panic() {
        // Forward 5/3 on full-range samples (e.g. 31/32-bit precision input)
        // wraps instead of overflow-panicking in debug builds.
        for &(x0, y0, w, h, nr) in GEOMS {
            let mut t = tilec(x0, y0, w, h, nr, 1);
            for (i, v) in t.data_storage.iter_mut().enumerate() {
                *v = if i % 3 == 0 { i32::MAX } else { i32::MIN };
            }
            opj_dwt_encode(None, &mut t).unwrap();
        }
    }

    #[test]
    fn zero_sized_levels() {
        // A width-1 tile on an odd origin has an empty (0-wide) level below
        // it; a 1-high one on an odd origin an empty row level. Both must be
        // no-ops for that level (C writes outside the empty row there).
        for &(x0, y0, w, h, nr) in &[
            (1, 0, 1, 4, 3),
            (0, 1, 4, 1, 3),
            (1, 1, 1, 1, 4),
            (3, 0, 1, 9, 2),
        ] {
            let mut t = tilec(x0, y0, w, h, nr, 9);
            let orig = t.data_storage.clone();
            opj_dwt_encode(None, &mut t).unwrap();
            opj_dwt_decode_tile(None, &mut t, nr).unwrap();
            assert_eq!(t.data_storage, orig, "geom {x0},{y0} {w}x{h} nr={nr}");
            let mut t = tilec(x0, y0, w, h, nr, 9);
            as_f32(&mut t);
            opj_dwt_encode_real(None, &mut t).unwrap();
            opj_dwt_decode_tile_97(None, &mut t, nr).unwrap();
        }
        // Empty tile component (null sample buffer): nothing to transform.
        for &(x0, y0, w, h) in &[(0, 0, 0, 5), (0, 0, 5, 0), (1, 1, 0, 0)] {
            let mut t = tilec(x0, y0, w, h, 3, 1);
            t.data_storage = Vec::new();
            t.data = core::ptr::null_mut();
            opj_dwt_decode_tile(None, &mut t, 3).unwrap();
            opj_dwt_decode_tile_97(None, &mut t, 3).unwrap();
            opj_dwt_encode(None, &mut t).unwrap();
            opj_dwt_encode_real(None, &mut t).unwrap();
        }
    }

    #[test]
    fn max_level_count_geometries() {
        // 33 resolutions (32 decomposition levels, the codestream maximum) on
        // tiny tiles near the end of the reference grid: most levels are
        // 1-sample or empty, with odd origins at every level.
        for &(x0, y0, w, h) in &[
            (i32::MAX - 3, 1, 2, 3),
            (1, i32::MAX - 2, 1, 2),
            ((1 << 30) + 1, (1 << 30) - 1, 3, 1),
        ] {
            let mut t = tilec(x0, y0, w, h, 33, 13);
            let orig = t.data_storage.clone();
            opj_dwt_encode(None, &mut t).unwrap();
            opj_dwt_decode_tile(None, &mut t, 33).unwrap();
            assert_eq!(t.data_storage, orig, "geom {x0},{y0} {w}x{h}");
            let mut t = tilec(x0, y0, w, h, 33, 13);
            as_f32(&mut t);
            opj_dwt_encode_real(None, &mut t).unwrap();
            opj_dwt_decode_tile_97(None, &mut t, 33).unwrap();
            for irr in [false, true] {
                let mut t = tilec(x0, y0, w, h, 33, 3);
                (t.win_x0, t.win_y0) = (x0 as u32, y0 as u32);
                (t.win_x1, t.win_y1) = ((x0 + w) as u32, (y0 + h) as u32);
                let top = &mut t.resolutions_storage[32];
                (top.win_x0, top.win_y0) = (x0 as u32, y0 as u32);
                (top.win_x1, top.win_y1) = ((x0 + w) as u32, (y0 + h) as u32);
                t.data_win_storage = vec![1; (w * h) as usize];
                t.data_win = t.data_win_storage.as_mut_ptr();
                if irr {
                    opj_dwt_decode_partial_97(&mut t, 33).unwrap();
                } else {
                    opj_dwt_decode_partial_tile(&mut t, 33).unwrap();
                }
                assert!(t.data_win_storage.iter().all(|&v| v == 0));
            }
        }
    }

    #[test]
    fn band_coordinates_large_level_counts() {
        let t = tcd::opj_tcd_tilecomp {
            numresolutions: 40,
            ..Default::default()
        };
        let mut x = 0;
        opj_dwt_get_band_coordinates(&t, 1, 1, 5, 0, 0, 0, Some(&mut x), None, None, None);
        assert_eq!(x, 0);
        opj_dwt_get_band_coordinates(&t, 1, 0, 5, 0, 0, 0, Some(&mut x), None, None, None);
        assert_eq!(x, 1);
    }
}
