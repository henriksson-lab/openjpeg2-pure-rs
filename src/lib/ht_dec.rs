//! High-throughput (HTJ2K, JPEG 2000 Part 15) cleanup-pass block decoder.
//!
//! Translated from the OpenJPEG core module `ht_dec`.

use super::{event, t1, tcd, thread};
use core::mem::size_of;
use core::ptr;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicBool, Ordering};

const J2K_CCP_CBLKSTY_VSC: u32 = 0x08;
/// Set once the "only cleanup pass is decoded" warning has been emitted, so it
/// is reported a single time across all threads (replaces the C double-checked
/// `static` flag).
static ONLY_CLEANUP_PASS_IS_DECODED: AtomicBool = AtomicBool::new(false);

/// Errors returned by high-throughput code-block cleanup decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HtDecodeError {
    InvalidMelSegmentSequence,
}

pub(crate) const VLC_TBL0: [u16; 1024] = [
    0x0023, 0x00a5, 0x0043, 0x0066, 0x0083, 0xa8ee, 0x0014, 0xd8df, 0x0023, 0x10be, 0x0043, 0xf5ff,
    0x0083, 0x207e, 0x0055, 0x515f, 0x0023, 0x0035, 0x0043, 0x444e, 0x0083, 0xc4ce, 0x0014, 0xcccf,
    0x0023, 0xe2fe, 0x0043, 0x99ff, 0x0083, 0x0096, 0x00c5, 0x313f, 0x0023, 0x00a5, 0x0043, 0x445e,
    0x0083, 0xc8ce, 0x0014, 0x11df, 0x0023, 0xf4fe, 0x0043, 0xfcff, 0x0083, 0x009e, 0x0055, 0x0077,
    0x0023, 0x0035, 0x0043, 0xf1ff, 0x0083, 0x88ae, 0x0014, 0x00b7, 0x0023, 0xf8fe, 0x0043, 0xe4ef,
    0x0083, 0x888e, 0x00c5, 0x111f, 0x0023, 0x00a5, 0x0043, 0x0066, 0x0083, 0xa8ee, 0x0014, 0x54df,
    0x0023, 0x10be, 0x0043, 0x22ef, 0x0083, 0x207e, 0x0055, 0x227f, 0x0023, 0x0035, 0x0043, 0x444e,
    0x0083, 0xc4ce, 0x0014, 0x11bf, 0x0023, 0xe2fe, 0x0043, 0x00f7, 0x0083, 0x0096, 0x00c5, 0x223f,
    0x0023, 0x00a5, 0x0043, 0x445e, 0x0083, 0xc8ce, 0x0014, 0x00d7, 0x0023, 0xf4fe, 0x0043, 0xbaff,
    0x0083, 0x009e, 0x0055, 0x006f, 0x0023, 0x0035, 0x0043, 0xe6ff, 0x0083, 0x88ae, 0x0014, 0xa2af,
    0x0023, 0xf8fe, 0x0043, 0x00e7, 0x0083, 0x888e, 0x00c5, 0x222f, 0x0002, 0x00c5, 0x0084, 0x207e,
    0x0002, 0xc4ce, 0x0024, 0x00f7, 0x0002, 0xa2fe, 0x0044, 0x0056, 0x0002, 0x009e, 0x0014, 0x00d7,
    0x0002, 0x10be, 0x0084, 0x0066, 0x0002, 0x88ae, 0x0024, 0x11df, 0x0002, 0xa8ee, 0x0044, 0x0036,
    0x0002, 0x888e, 0x0014, 0x111f, 0x0002, 0x00c5, 0x0084, 0x006e, 0x0002, 0x88ce, 0x0024, 0x88ff,
    0x0002, 0xb8fe, 0x0044, 0x444e, 0x0002, 0x0096, 0x0014, 0x00b7, 0x0002, 0xe4fe, 0x0084, 0x445e,
    0x0002, 0x00a6, 0x0024, 0x00e7, 0x0002, 0x54de, 0x0044, 0x222e, 0x0002, 0x003e, 0x0014, 0x0077,
    0x0002, 0x00c5, 0x0084, 0x207e, 0x0002, 0xc4ce, 0x0024, 0xf1ff, 0x0002, 0xa2fe, 0x0044, 0x0056,
    0x0002, 0x009e, 0x0014, 0x11bf, 0x0002, 0x10be, 0x0084, 0x0066, 0x0002, 0x88ae, 0x0024, 0x22ef,
    0x0002, 0xa8ee, 0x0044, 0x0036, 0x0002, 0x888e, 0x0014, 0x227f, 0x0002, 0x00c5, 0x0084, 0x006e,
    0x0002, 0x88ce, 0x0024, 0xe4ef, 0x0002, 0xb8fe, 0x0044, 0x444e, 0x0002, 0x0096, 0x0014, 0xa2af,
    0x0002, 0xe4fe, 0x0084, 0x445e, 0x0002, 0x00a6, 0x0024, 0xd8df, 0x0002, 0x54de, 0x0044, 0x222e,
    0x0002, 0x003e, 0x0014, 0x515f, 0x0002, 0x0055, 0x0084, 0x0066, 0x0002, 0x88de, 0x0024, 0x32ff,
    0x0002, 0x11fe, 0x0044, 0x444e, 0x0002, 0x00ae, 0x0014, 0x00b7, 0x0002, 0x317e, 0x0084, 0x515e,
    0x0002, 0x00c6, 0x0024, 0x00d7, 0x0002, 0x20ee, 0x0044, 0x111e, 0x0002, 0x009e, 0x0014, 0x0077,
    0x0002, 0x0055, 0x0084, 0x545e, 0x0002, 0x44ce, 0x0024, 0x00e7, 0x0002, 0xf1fe, 0x0044, 0x0036,
    0x0002, 0x00a6, 0x0014, 0x555f, 0x0002, 0x74fe, 0x0084, 0x113e, 0x0002, 0x20be, 0x0024, 0x747f,
    0x0002, 0xc4de, 0x0044, 0xf8ff, 0x0002, 0x0096, 0x0014, 0x222f, 0x0002, 0x0055, 0x0084, 0x0066,
    0x0002, 0x88de, 0x0024, 0x00f7, 0x0002, 0x11fe, 0x0044, 0x444e, 0x0002, 0x00ae, 0x0014, 0x888f,
    0x0002, 0x317e, 0x0084, 0x515e, 0x0002, 0x00c6, 0x0024, 0xc8cf, 0x0002, 0x20ee, 0x0044, 0x111e,
    0x0002, 0x009e, 0x0014, 0x006f, 0x0002, 0x0055, 0x0084, 0x545e, 0x0002, 0x44ce, 0x0024, 0xd1df,
    0x0002, 0xf1fe, 0x0044, 0x0036, 0x0002, 0x00a6, 0x0014, 0x227f, 0x0002, 0x74fe, 0x0084, 0x113e,
    0x0002, 0x20be, 0x0024, 0x22bf, 0x0002, 0xc4de, 0x0044, 0x22ef, 0x0002, 0x0096, 0x0014, 0x323f,
    0x0003, 0xd4de, 0xf4fd, 0xfcff, 0x0014, 0x113e, 0x0055, 0x888f, 0x0003, 0x32be, 0x0085, 0x00e7,
    0x0025, 0x515e, 0xaafe, 0x727f, 0x0003, 0x44ce, 0xf8fd, 0x44ef, 0x0014, 0x647e, 0x0045, 0xa2af,
    0x0003, 0x00a6, 0x555d, 0x99df, 0xf1fd, 0x0036, 0xf5fe, 0x626f, 0x0003, 0xd1de, 0xf4fd, 0xe6ff,
    0x0014, 0x717e, 0x0055, 0xb1bf, 0x0003, 0x88ae, 0x0085, 0xd5df, 0x0025, 0x444e, 0xf2fe, 0x667f,
    0x0003, 0x00c6, 0xf8fd, 0xe2ef, 0x0014, 0x545e, 0x0045, 0x119f, 0x0003, 0x0096, 0x555d, 0xc8cf,
    0xf1fd, 0x111e, 0xc8ee, 0x0067, 0x0003, 0xd4de, 0xf4fd, 0xf3ff, 0x0014, 0x113e, 0x0055, 0x11bf,
    0x0003, 0x32be, 0x0085, 0xd8df, 0x0025, 0x515e, 0xaafe, 0x222f, 0x0003, 0x44ce, 0xf8fd, 0x00f7,
    0x0014, 0x647e, 0x0045, 0x989f, 0x0003, 0x00a6, 0x555d, 0x00d7, 0xf1fd, 0x0036, 0xf5fe, 0x446f,
    0x0003, 0xd1de, 0xf4fd, 0xb9ff, 0x0014, 0x717e, 0x0055, 0x00b7, 0x0003, 0x88ae, 0x0085, 0xdcdf,
    0x0025, 0x444e, 0xf2fe, 0x0077, 0x0003, 0x00c6, 0xf8fd, 0xe4ef, 0x0014, 0x545e, 0x0045, 0x737f,
    0x0003, 0x0096, 0x555d, 0xb8bf, 0xf1fd, 0x111e, 0xc8ee, 0x323f, 0x0002, 0x00a5, 0x0084, 0x407e,
    0x0002, 0x10de, 0x0024, 0x11df, 0x0002, 0x72fe, 0x0044, 0x0056, 0x0002, 0xa8ae, 0x0014, 0xb2bf,
    0x0002, 0x0096, 0x0084, 0x0066, 0x0002, 0x00c6, 0x0024, 0x00e7, 0x0002, 0xc8ee, 0x0044, 0x222e,
    0x0002, 0x888e, 0x0014, 0x0077, 0x0002, 0x00a5, 0x0084, 0x006e, 0x0002, 0x88ce, 0x0024, 0x00f7,
    0x0002, 0x91fe, 0x0044, 0x0036, 0x0002, 0xa2ae, 0x0014, 0xaaaf, 0x0002, 0xb8fe, 0x0084, 0x005e,
    0x0002, 0x00be, 0x0024, 0xc4cf, 0x0002, 0x44ee, 0x0044, 0xf4ff, 0x0002, 0x223e, 0x0014, 0x111f,
    0x0002, 0x00a5, 0x0084, 0x407e, 0x0002, 0x10de, 0x0024, 0x99ff, 0x0002, 0x72fe, 0x0044, 0x0056,
    0x0002, 0xa8ae, 0x0014, 0x00b7, 0x0002, 0x0096, 0x0084, 0x0066, 0x0002, 0x00c6, 0x0024, 0x00d7,
    0x0002, 0xc8ee, 0x0044, 0x222e, 0x0002, 0x888e, 0x0014, 0x444f, 0x0002, 0x00a5, 0x0084, 0x006e,
    0x0002, 0x88ce, 0x0024, 0xe2ef, 0x0002, 0x91fe, 0x0044, 0x0036, 0x0002, 0xa2ae, 0x0014, 0x447f,
    0x0002, 0xb8fe, 0x0084, 0x005e, 0x0002, 0x00be, 0x0024, 0x009f, 0x0002, 0x44ee, 0x0044, 0x76ff,
    0x0002, 0x223e, 0x0014, 0x313f, 0x0003, 0x00c6, 0x0085, 0xd9ff, 0xf2fd, 0x647e, 0xf1fe, 0x99bf,
    0x0003, 0xa2ae, 0x0025, 0x66ef, 0xf4fd, 0x0056, 0xe2ee, 0x737f, 0x0003, 0x98be, 0x0045, 0x00f7,
    0xf8fd, 0x0066, 0x76fe, 0x889f, 0x0003, 0x888e, 0x0015, 0xd5df, 0x00a5, 0x222e, 0x98de, 0x444f,
    0x0003, 0xb2be, 0x0085, 0xfcff, 0xf2fd, 0x226e, 0x0096, 0x00b7, 0x0003, 0xaaae, 0x0025, 0xd1df,
    0xf4fd, 0x0036, 0xd4de, 0x646f, 0x0003, 0xa8ae, 0x0045, 0xeaef, 0xf8fd, 0x445e, 0xe8ee, 0x717f,
    0x0003, 0x323e, 0x0015, 0xc4cf, 0x00a5, 0xfaff, 0x88ce, 0x313f, 0x0003, 0x00c6, 0x0085, 0x77ff,
    0xf2fd, 0x647e, 0xf1fe, 0xb3bf, 0x0003, 0xa2ae, 0x0025, 0x00e7, 0xf4fd, 0x0056, 0xe2ee, 0x0077,
    0x0003, 0x98be, 0x0045, 0xe4ef, 0xf8fd, 0x0066, 0x76fe, 0x667f, 0x0003, 0x888e, 0x0015, 0x00d7,
    0x00a5, 0x222e, 0x98de, 0x333f, 0x0003, 0xb2be, 0x0085, 0x75ff, 0xf2fd, 0x226e, 0x0096, 0x919f,
    0x0003, 0xaaae, 0x0025, 0x99df, 0xf4fd, 0x0036, 0xd4de, 0x515f, 0x0003, 0xa8ae, 0x0045, 0xecef,
    0xf8fd, 0x445e, 0xe8ee, 0x727f, 0x0003, 0x323e, 0x0015, 0xb1bf, 0x00a5, 0xf3ff, 0x88ce, 0x111f,
    0x0003, 0x54de, 0xf2fd, 0x111e, 0x0014, 0x647e, 0xf8fe, 0xcccf, 0x0003, 0x91be, 0x0045, 0x22ef,
    0x0025, 0x222e, 0xf3fe, 0x888f, 0x0003, 0x00c6, 0x0085, 0x00f7, 0x0014, 0x115e, 0xfcfe, 0xa8af,
    0x0003, 0x00a6, 0x0035, 0xc8df, 0xf1fd, 0x313e, 0x66fe, 0x646f, 0x0003, 0xc8ce, 0xf2fd, 0xf5ff,
    0x0014, 0x0066, 0xf4fe, 0xbabf, 0x0003, 0x22ae, 0x0045, 0x00e7, 0x0025, 0x323e, 0xeafe, 0x737f,
    0x0003, 0xb2be, 0x0085, 0x55df, 0x0014, 0x0056, 0x717e, 0x119f, 0x0003, 0x0096, 0x0035, 0xc4cf,
    0xf1fd, 0x333e, 0xe8ee, 0x444f, 0x0003, 0x54de, 0xf2fd, 0x111e, 0x0014, 0x647e, 0xf8fe, 0x99bf,
    0x0003, 0x91be, 0x0045, 0xe2ef, 0x0025, 0x222e, 0xf3fe, 0x667f, 0x0003, 0x00c6, 0x0085, 0xe4ef,
    0x0014, 0x115e, 0xfcfe, 0x989f, 0x0003, 0x00a6, 0x0035, 0x00d7, 0xf1fd, 0x313e, 0x66fe, 0x226f,
    0x0003, 0xc8ce, 0xf2fd, 0xb9ff, 0x0014, 0x0066, 0xf4fe, 0x00b7, 0x0003, 0x22ae, 0x0045, 0xd1df,
    0x0025, 0x323e, 0xeafe, 0x0077, 0x0003, 0xb2be, 0x0085, 0xecef, 0x0014, 0x0056, 0x717e, 0x727f,
    0x0003, 0x0096, 0x0035, 0xb8bf, 0xf1fd, 0x333e, 0xe8ee, 0x545f, 0xf1fc, 0xd1de, 0xfafd, 0x00d7,
    0xf8fc, 0x0016, 0xfffd, 0x747f, 0xf4fc, 0x717e, 0xf3fd, 0xb3bf, 0xf2fc, 0xeaef, 0xe8ee, 0x444f,
    0xf1fc, 0x22ae, 0x0005, 0xb8bf, 0xf8fc, 0x00f7, 0xfcfe, 0x0077, 0xf4fc, 0x115e, 0xf5fd, 0x757f,
    0xf2fc, 0xd8df, 0xe2ee, 0x333f, 0xf1fc, 0xb2be, 0xfafd, 0x88cf, 0xf8fc, 0xfbff, 0xfffd, 0x737f,
    0xf4fc, 0x006e, 0xf3fd, 0x00b7, 0xf2fc, 0x66ef, 0xf9fe, 0x313f, 0xf1fc, 0x009e, 0x0005, 0xbabf,
    0xf8fc, 0xfdff, 0xf6fe, 0x0067, 0xf4fc, 0x0026, 0xf5fd, 0x888f, 0xf2fc, 0xdcdf, 0xd4de, 0x222f,
    0xf1fc, 0xd1de, 0xfafd, 0xc4cf, 0xf8fc, 0x0016, 0xfffd, 0x727f, 0xf4fc, 0x717e, 0xf3fd, 0x99bf,
    0xf2fc, 0xecef, 0xe8ee, 0x0047, 0xf1fc, 0x22ae, 0x0005, 0x00a7, 0xf8fc, 0xf7ff, 0xfcfe, 0x0057,
    0xf4fc, 0x115e, 0xf5fd, 0x0097, 0xf2fc, 0xd5df, 0xe2ee, 0x0037, 0xf1fc, 0xb2be, 0xfafd, 0x00c7,
    0xf8fc, 0xfeff, 0xfffd, 0x667f, 0xf4fc, 0x006e, 0xf3fd, 0xa8af, 0xf2fc, 0x00e7, 0xf9fe, 0x323f,
    0xf1fc, 0x009e, 0x0005, 0xb1bf, 0xf8fc, 0xe4ef, 0xf6fe, 0x545f, 0xf4fc, 0x0026, 0xf5fd, 0x0087,
    0xf2fc, 0x99df, 0xd4de, 0x111f,
];

pub(crate) const VLC_TBL1: [u16; 1024] = [
    0x0013, 0x0065, 0x0043, 0x00de, 0x0083, 0x888d, 0x0023, 0x444e, 0x0013, 0x00a5, 0x0043, 0x88ae,
    0x0083, 0x0035, 0x0023, 0x00d7, 0x0013, 0x00c5, 0x0043, 0x009e, 0x0083, 0x0055, 0x0023, 0x222e,
    0x0013, 0x0095, 0x0043, 0x007e, 0x0083, 0x10fe, 0x0023, 0x0077, 0x0013, 0x0065, 0x0043, 0x88ce,
    0x0083, 0x888d, 0x0023, 0x111e, 0x0013, 0x00a5, 0x0043, 0x005e, 0x0083, 0x0035, 0x0023, 0x00e7,
    0x0013, 0x00c5, 0x0043, 0x00be, 0x0083, 0x0055, 0x0023, 0x11ff, 0x0013, 0x0095, 0x0043, 0x003e,
    0x0083, 0x40ee, 0x0023, 0xa2af, 0x0013, 0x0065, 0x0043, 0x00de, 0x0083, 0x888d, 0x0023, 0x444e,
    0x0013, 0x00a5, 0x0043, 0x88ae, 0x0083, 0x0035, 0x0023, 0x44ef, 0x0013, 0x00c5, 0x0043, 0x009e,
    0x0083, 0x0055, 0x0023, 0x222e, 0x0013, 0x0095, 0x0043, 0x007e, 0x0083, 0x10fe, 0x0023, 0x00b7,
    0x0013, 0x0065, 0x0043, 0x88ce, 0x0083, 0x888d, 0x0023, 0x111e, 0x0013, 0x00a5, 0x0043, 0x005e,
    0x0083, 0x0035, 0x0023, 0xc4cf, 0x0013, 0x00c5, 0x0043, 0x00be, 0x0083, 0x0055, 0x0023, 0x00f7,
    0x0013, 0x0095, 0x0043, 0x003e, 0x0083, 0x40ee, 0x0023, 0x006f, 0x0001, 0x0084, 0x0001, 0x0056,
    0x0001, 0x0014, 0x0001, 0x00d7, 0x0001, 0x0024, 0x0001, 0x0096, 0x0001, 0x0045, 0x0001, 0x0077,
    0x0001, 0x0084, 0x0001, 0x00c6, 0x0001, 0x0014, 0x0001, 0x888f, 0x0001, 0x0024, 0x0001, 0x00f7,
    0x0001, 0x0035, 0x0001, 0x222f, 0x0001, 0x0084, 0x0001, 0x40fe, 0x0001, 0x0014, 0x0001, 0x00b7,
    0x0001, 0x0024, 0x0001, 0x00bf, 0x0001, 0x0045, 0x0001, 0x0067, 0x0001, 0x0084, 0x0001, 0x00a6,
    0x0001, 0x0014, 0x0001, 0x444f, 0x0001, 0x0024, 0x0001, 0x00e7, 0x0001, 0x0035, 0x0001, 0x113f,
    0x0001, 0x0084, 0x0001, 0x0056, 0x0001, 0x0014, 0x0001, 0x00cf, 0x0001, 0x0024, 0x0001, 0x0096,
    0x0001, 0x0045, 0x0001, 0x006f, 0x0001, 0x0084, 0x0001, 0x00c6, 0x0001, 0x0014, 0x0001, 0x009f,
    0x0001, 0x0024, 0x0001, 0x00ef, 0x0001, 0x0035, 0x0001, 0x323f, 0x0001, 0x0084, 0x0001, 0x40fe,
    0x0001, 0x0014, 0x0001, 0x00af, 0x0001, 0x0024, 0x0001, 0x44ff, 0x0001, 0x0045, 0x0001, 0x005f,
    0x0001, 0x0084, 0x0001, 0x00a6, 0x0001, 0x0014, 0x0001, 0x007f, 0x0001, 0x0024, 0x0001, 0x00df,
    0x0001, 0x0035, 0x0001, 0x111f, 0x0001, 0x0024, 0x0001, 0x0056, 0x0001, 0x0085, 0x0001, 0x00bf,
    0x0001, 0x0014, 0x0001, 0x00f7, 0x0001, 0x00c6, 0x0001, 0x0077, 0x0001, 0x0024, 0x0001, 0xf8ff,
    0x0001, 0x0045, 0x0001, 0x007f, 0x0001, 0x0014, 0x0001, 0x00df, 0x0001, 0x00a6, 0x0001, 0x313f,
    0x0001, 0x0024, 0x0001, 0x222e, 0x0001, 0x0085, 0x0001, 0x00b7, 0x0001, 0x0014, 0x0001, 0x44ef,
    0x0001, 0xa2ae, 0x0001, 0x0067, 0x0001, 0x0024, 0x0001, 0x51ff, 0x0001, 0x0045, 0x0001, 0x0097,
    0x0001, 0x0014, 0x0001, 0x00cf, 0x0001, 0x0036, 0x0001, 0x223f, 0x0001, 0x0024, 0x0001, 0x0056,
    0x0001, 0x0085, 0x0001, 0xb2bf, 0x0001, 0x0014, 0x0001, 0x40ef, 0x0001, 0x00c6, 0x0001, 0x006f,
    0x0001, 0x0024, 0x0001, 0x72ff, 0x0001, 0x0045, 0x0001, 0x009f, 0x0001, 0x0014, 0x0001, 0x00d7,
    0x0001, 0x00a6, 0x0001, 0x444f, 0x0001, 0x0024, 0x0001, 0x222e, 0x0001, 0x0085, 0x0001, 0xa8af,
    0x0001, 0x0014, 0x0001, 0x00e7, 0x0001, 0xa2ae, 0x0001, 0x005f, 0x0001, 0x0024, 0x0001, 0x44ff,
    0x0001, 0x0045, 0x0001, 0x888f, 0x0001, 0x0014, 0x0001, 0xaaaf, 0x0001, 0x0036, 0x0001, 0x111f,
    0x0002, 0xf8fe, 0x0024, 0x0056, 0x0002, 0x00b6, 0x0085, 0x66ff, 0x0002, 0x00ce, 0x0014, 0x111e,
    0x0002, 0x0096, 0x0035, 0xa8af, 0x0002, 0x00f6, 0x0024, 0x313e, 0x0002, 0x00a6, 0x0045, 0xb3bf,
    0x0002, 0xb2be, 0x0014, 0xf5ff, 0x0002, 0x0066, 0x517e, 0x545f, 0x0002, 0xf2fe, 0x0024, 0x222e,
    0x0002, 0x22ae, 0x0085, 0x44ef, 0x0002, 0x00c6, 0x0014, 0xf4ff, 0x0002, 0x0076, 0x0035, 0x447f,
    0x0002, 0x40de, 0x0024, 0x323e, 0x0002, 0x009e, 0x0045, 0x00d7, 0x0002, 0x88be, 0x0014, 0xfaff,
    0x0002, 0x115e, 0xf1fe, 0x444f, 0x0002, 0xf8fe, 0x0024, 0x0056, 0x0002, 0x00b6, 0x0085, 0xc8ef,
    0x0002, 0x00ce, 0x0014, 0x111e, 0x0002, 0x0096, 0x0035, 0x888f, 0x0002, 0x00f6, 0x0024, 0x313e,
    0x0002, 0x00a6, 0x0045, 0x44df, 0x0002, 0xb2be, 0x0014, 0xa8ff, 0x0002, 0x0066, 0x517e, 0x006f,
    0x0002, 0xf2fe, 0x0024, 0x222e, 0x0002, 0x22ae, 0x0085, 0x00e7, 0x0002, 0x00c6, 0x0014, 0xe2ef,
    0x0002, 0x0076, 0x0035, 0x727f, 0x0002, 0x40de, 0x0024, 0x323e, 0x0002, 0x009e, 0x0045, 0xb1bf,
    0x0002, 0x88be, 0x0014, 0x73ff, 0x0002, 0x115e, 0xf1fe, 0x333f, 0x0001, 0x0084, 0x0001, 0x20ee,
    0x0001, 0x00c5, 0x0001, 0xc4cf, 0x0001, 0x0044, 0x0001, 0x32ff, 0x0001, 0x0015, 0x0001, 0x888f,
    0x0001, 0x0084, 0x0001, 0x0066, 0x0001, 0x0025, 0x0001, 0x00af, 0x0001, 0x0044, 0x0001, 0x22ef,
    0x0001, 0x00a6, 0x0001, 0x005f, 0x0001, 0x0084, 0x0001, 0x444e, 0x0001, 0x00c5, 0x0001, 0xcccf,
    0x0001, 0x0044, 0x0001, 0x00f7, 0x0001, 0x0015, 0x0001, 0x006f, 0x0001, 0x0084, 0x0001, 0x0056,
    0x0001, 0x0025, 0x0001, 0x009f, 0x0001, 0x0044, 0x0001, 0x00df, 0x0001, 0x30fe, 0x0001, 0x222f,
    0x0001, 0x0084, 0x0001, 0x20ee, 0x0001, 0x00c5, 0x0001, 0xc8cf, 0x0001, 0x0044, 0x0001, 0x11ff,
    0x0001, 0x0015, 0x0001, 0x0077, 0x0001, 0x0084, 0x0001, 0x0066, 0x0001, 0x0025, 0x0001, 0x007f,
    0x0001, 0x0044, 0x0001, 0x00e7, 0x0001, 0x00a6, 0x0001, 0x0037, 0x0001, 0x0084, 0x0001, 0x444e,
    0x0001, 0x00c5, 0x0001, 0x00b7, 0x0001, 0x0044, 0x0001, 0x00bf, 0x0001, 0x0015, 0x0001, 0x003f,
    0x0001, 0x0084, 0x0001, 0x0056, 0x0001, 0x0025, 0x0001, 0x0097, 0x0001, 0x0044, 0x0001, 0x00d7,
    0x0001, 0x30fe, 0x0001, 0x111f, 0x0002, 0xa8ee, 0x0044, 0x888e, 0x0002, 0x00d6, 0x00c5, 0xf3ff,
    0x0002, 0xfcfe, 0x0025, 0x003e, 0x0002, 0x00b6, 0x0055, 0xd8df, 0x0002, 0xf8fe, 0x0044, 0x0066,
    0x0002, 0x207e, 0x0085, 0x99ff, 0x0002, 0x00e6, 0x00f5, 0x0036, 0x0002, 0x00a6, 0x0015, 0x009f,
    0x0002, 0xf2fe, 0x0044, 0x0076, 0x0002, 0x44ce, 0x00c5, 0x76ff, 0x0002, 0xf1fe, 0x0025, 0x444e,
    0x0002, 0x00ae, 0x0055, 0xc8cf, 0x0002, 0xf4fe, 0x0044, 0x445e, 0x0002, 0x10be, 0x0085, 0xe4ef,
    0x0002, 0x54de, 0x00f5, 0x111e, 0x0002, 0x0096, 0x0015, 0x222f, 0x0002, 0xa8ee, 0x0044, 0x888e,
    0x0002, 0x00d6, 0x00c5, 0xfaff, 0x0002, 0xfcfe, 0x0025, 0x003e, 0x0002, 0x00b6, 0x0055, 0x11bf,
    0x0002, 0xf8fe, 0x0044, 0x0066, 0x0002, 0x207e, 0x0085, 0x22ef, 0x0002, 0x00e6, 0x00f5, 0x0036,
    0x0002, 0x00a6, 0x0015, 0x227f, 0x0002, 0xf2fe, 0x0044, 0x0076, 0x0002, 0x44ce, 0x00c5, 0xd5ff,
    0x0002, 0xf1fe, 0x0025, 0x444e, 0x0002, 0x00ae, 0x0055, 0x006f, 0x0002, 0xf4fe, 0x0044, 0x445e,
    0x0002, 0x10be, 0x0085, 0x11df, 0x0002, 0x54de, 0x00f5, 0x111e, 0x0002, 0x0096, 0x0015, 0x515f,
    0x0003, 0x00f6, 0x0014, 0x111e, 0x0044, 0x888e, 0x00a5, 0xd4df, 0x0003, 0xa2ae, 0x0055, 0x76ff,
    0x0024, 0x223e, 0x00b6, 0xaaaf, 0x0003, 0x00e6, 0x0014, 0xf5ff, 0x0044, 0x0066, 0x0085, 0xcccf,
    0x0003, 0x009e, 0x00c5, 0x44ef, 0x0024, 0x0036, 0xf8fe, 0x317f, 0x0003, 0xe8ee, 0x0014, 0xf1ff,
    0x0044, 0x0076, 0x00a5, 0xc4cf, 0x0003, 0x227e, 0x0055, 0xd1df, 0x0024, 0x444e, 0xf4fe, 0x515f,
    0x0003, 0x00d6, 0x0014, 0xe2ef, 0x0044, 0x445e, 0x0085, 0x22bf, 0x0003, 0x0096, 0x00c5, 0xc8df,
    0x0024, 0x222e, 0xf2fe, 0x226f, 0x0003, 0x00f6, 0x0014, 0x111e, 0x0044, 0x888e, 0x00a5, 0xb1bf,
    0x0003, 0xa2ae, 0x0055, 0x33ff, 0x0024, 0x223e, 0x00b6, 0xa8af, 0x0003, 0x00e6, 0x0014, 0xb9ff,
    0x0044, 0x0066, 0x0085, 0xa8bf, 0x0003, 0x009e, 0x00c5, 0xe4ef, 0x0024, 0x0036, 0xf8fe, 0x646f,
    0x0003, 0xe8ee, 0x0014, 0xfcff, 0x0044, 0x0076, 0x00a5, 0xc8cf, 0x0003, 0x227e, 0x0055, 0xeaef,
    0x0024, 0x444e, 0xf4fe, 0x747f, 0x0003, 0x00d6, 0x0014, 0xfaff, 0x0044, 0x445e, 0x0085, 0xb2bf,
    0x0003, 0x0096, 0x00c5, 0x44df, 0x0024, 0x222e, 0xf2fe, 0x313f, 0x00f3, 0xfafe, 0xf1fd, 0x0036,
    0x0004, 0x32be, 0x0075, 0x11df, 0x00f3, 0x54de, 0xf2fd, 0xe4ef, 0x00d5, 0x717e, 0xfcfe, 0x737f,
    0x00f3, 0xf3fe, 0xf8fd, 0x111e, 0x0004, 0x0096, 0x0055, 0xb1bf, 0x00f3, 0x00ce, 0x00b5, 0xd8df,
    0xf4fd, 0x0066, 0xb9fe, 0x545f, 0x00f3, 0x76fe, 0xf1fd, 0x0026, 0x0004, 0x00a6, 0x0075, 0x009f,
    0x00f3, 0x00ae, 0xf2fd, 0xf7ff, 0x00d5, 0x0046, 0xf5fe, 0x747f, 0x00f3, 0x00e6, 0xf8fd, 0x0016,
    0x0004, 0x0086, 0x0055, 0x888f, 0x00f3, 0x00c6, 0x00b5, 0xe2ef, 0xf4fd, 0x115e, 0xa8ee, 0x113f,
    0x00f3, 0xfafe, 0xf1fd, 0x0036, 0x0004, 0x32be, 0x0075, 0xd1df, 0x00f3, 0x54de, 0xf2fd, 0xfbff,
    0x00d5, 0x717e, 0xfcfe, 0x447f, 0x00f3, 0xf3fe, 0xf8fd, 0x111e, 0x0004, 0x0096, 0x0055, 0x727f,
    0x00f3, 0x00ce, 0x00b5, 0x22ef, 0xf4fd, 0x0066, 0xb9fe, 0x444f, 0x00f3, 0x76fe, 0xf1fd, 0x0026,
    0x0004, 0x00a6, 0x0075, 0x11bf, 0x00f3, 0x00ae, 0xf2fd, 0xffff, 0x00d5, 0x0046, 0xf5fe, 0x323f,
    0x00f3, 0x00e6, 0xf8fd, 0x0016, 0x0004, 0x0086, 0x0055, 0x006f, 0x00f3, 0x00c6, 0x00b5, 0xb8bf,
    0xf4fd, 0x115e, 0xa8ee, 0x222f,
];

// Translation scaffold for OpenJPEG core module `ht_dec`.

/// MEL segment decoder state for HT cleanup pass decoding.
///
/// Reads the MEL bitstream forward out of a borrowed codeblock buffer; `pos` is
/// the index of the next byte and `size` mirrors the C "bytes remaining" counter
/// (which is allowed to go negative once the segment is exhausted).
#[derive(Clone, Copy, Debug)]
pub struct dec_mel<'a> {
    data: &'a [u8],
    pos: usize,
    tmp: u64,
    bits: i32,
    size: i32,
    unstuff: i32,
    k: i32,
    num_runs: i32,
    runs: u64,
}

/// Reverse bit-reader state used by HT cleanup pass decoding.
///
/// Reads backward through a borrowed codeblock buffer; `pos` is the index of the
/// next byte to read and decreases as bytes are consumed (signed, since it may
/// pass below the buffer start once `size` is exhausted, matching the C).
#[derive(Clone, Copy, Debug)]
pub struct rev_struct<'a> {
    data: &'a [u8],
    pos: isize,
    tmp: u64,
    bits: u32,
    size: i32,
    unstuff: i32,
}

/// Forward bit-reader state used by HT cleanup pass decoding.
///
/// Reads forward through a borrowed buffer; `pos` is the index of the next byte.
/// Once `size` is exhausted, reads synthesize the `x` padding byte (0x00 or 0xFF).
#[derive(Clone, Copy, Debug)]
pub struct frwd_struct<'a> {
    data: &'a [u8],
    pos: usize,
    tmp: u64,
    bits: u32,
    unstuff: i32,
    size: i32,
    x: u32,
}

/// Original C function: `read_le_uint32` (openjpeg/src/lib/openjp2/ht_dec.c:131).
pub fn read_le_uint32(data_in: &[u8]) -> u32 {
    assert!(data_in.len() >= 4);
    u32::from_le_bytes([data_in[0], data_in[1], data_in[2], data_in[3]])
}

impl<'a> dec_mel<'a> {
    /// Original C function: `mel_read` (openjpeg/src/lib/openjp2/ht_dec.c:177).
    pub fn read(&mut self) {
        let mut val = 0xFFFF_FFFFu32;
        let mut bits: i32;
        let mut t: u32;
        let mut unstuff: i32;

        if self.bits > 32 {
            return;
        }

        if self.size > 4 {
            val = read_le_uint32(&self.data[self.pos..self.pos + 4]);
            self.pos += 4;
            self.size -= 4;
        } else if self.size > 0 {
            let mut i = 0;
            while self.size > 1 {
                let v = self.data[self.pos] as u32;
                self.pos += 1;
                let m = !(0xFFu32 << i);
                val = (val & m) | (v << i);
                self.size -= 1;
                i += 8;
            }
            let mut v = self.data[self.pos] as u32;
            self.pos += 1;
            v |= 0xF;
            let m = !(0xFFu32 << i);
            val = (val & m) | (v << i);
            self.size -= 1;
        }

        bits = 32 - self.unstuff;

        t = val & 0xFF;
        unstuff = ((val & 0xFF) == 0xFF) as i32;
        bits -= unstuff;
        t <<= 8 - unstuff;

        t |= (val >> 8) & 0xFF;
        unstuff = (((val >> 8) & 0xFF) == 0xFF) as i32;
        bits -= unstuff;
        t <<= 8 - unstuff;

        t |= (val >> 16) & 0xFF;
        unstuff = (((val >> 16) & 0xFF) == 0xFF) as i32;
        bits -= unstuff;
        t <<= 8 - unstuff;

        t |= (val >> 24) & 0xFF;
        self.unstuff = (((val >> 24) & 0xFF) == 0xFF) as i32;

        self.tmp |= (t as u64) << (64 - bits - self.bits);
        self.bits += bits;
    }

    /// Original C function: `mel_decode` (openjpeg/src/lib/openjp2/ht_dec.c:259).
    pub fn decode(&mut self) {
        const MEL_EXP: [i32; 13] = [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 5];

        if self.bits < 6 {
            self.read();
        }

        while self.bits >= 6 && self.num_runs < 8 {
            let mut eval = MEL_EXP[self.k as usize];
            let mut run;
            if (self.tmp & (1u64 << 63)) != 0 {
                run = 1 << eval;
                run -= 1;
                self.k = if self.k + 1 < 12 { self.k + 1 } else { 12 };
                self.tmp <<= 1;
                self.bits -= 1;
                run <<= 1;
            } else {
                run = (self.tmp >> (63 - eval)) as i32 & ((1 << eval) - 1);
                self.k = if self.k - 1 > 0 { self.k - 1 } else { 0 };
                self.tmp <<= eval + 1;
                self.bits -= eval + 1;
                run = (run << 1) + 1;
            }
            eval = self.num_runs * 7;
            self.runs &= !(0x3Fu64 << eval);
            self.runs |= (run as u64) << eval;
            self.num_runs += 1;
        }
    }

    /// Original C function: `mel_init` (openjpeg/src/lib/openjp2/ht_dec.c:309).
    ///
    /// `data` is the whole codeblock buffer; the MEL segment starts `lcup - scup`
    /// bytes in.
    pub fn init(data: &'a [u8], lcup: i32, scup: i32) -> Result<Self, HtDecodeError> {
        let mut mel = dec_mel {
            data,
            pos: (lcup - scup) as usize,
            bits: 0,
            tmp: 0,
            unstuff: 0,
            size: scup - 1,
            k: 0,
            num_runs: 0,
            runs: 0,
        };

        // The C code consumes `4 - (address & 3)` bytes here, to align its
        // later 32-bit loads; only these bytes get the stuffing check below,
        // so whether a malformed MEL segment is rejected depended on where
        // the code-block bytes happen to sit in memory (e.g. in place in the
        // tile buffer single-threaded vs. copied multi-threaded). The decoded
        // bits do not depend on this count, so always take 4 bytes: the
        // result is deterministic and the check covers every byte C could
        // check. Valid MEL segments never trip it.
        let num = 4;
        for _ in 0..num {
            if mel.unstuff != 0 && mel.data[mel.pos] > 0x8F {
                return Err(HtDecodeError::InvalidMelSegmentSequence);
            }
            let d = if mel.size > 0 {
                mel.data[mel.pos] as u64
            } else {
                0xFF
            };
            let d = if mel.size == 1 { d | 0xF } else { d };
            if mel.size > 0 {
                mel.pos += 1;
            }
            mel.size -= 1;
            let d_bits = 8 - mel.unstuff;
            mel.tmp = (mel.tmp << d_bits) | d;
            mel.bits += d_bits;
            mel.unstuff = ((d & 0xFF) == 0xFF) as i32;
        }
        mel.tmp <<= 64 - mel.bits;
        Ok(mel)
    }

    /// Original C function: `mel_get_run` (openjpeg/src/lib/openjp2/ht_dec.c:359).
    pub fn get_run(&mut self) -> i32 {
        if self.num_runs == 0 {
            self.decode();
        }

        let t = (self.runs & 0x7F) as i32;
        self.runs >>= 7;
        self.num_runs -= 1;
        t
    }
}

impl<'a> rev_struct<'a> {
    /// Original C function: `rev_read` (openjpeg/src/lib/openjp2/ht_dec.c:407).
    ///
    /// # Invariants
    /// `self.data` must point inside the reverse-readable VLC byte buffer described by `self.size`.
    pub fn read(&mut self) {
        let mut val = 0u32;
        let mut tmp;
        let mut bits;
        let mut unstuff;

        if self.bits > 32 {
            return;
        }
        if self.size > 3 {
            val = read_le_uint32(&self.data[(self.pos - 3) as usize..(self.pos + 1) as usize]);
            self.pos -= 4;
            self.size -= 4;
        } else if self.size > 0 {
            let mut i = 24;
            while self.size > 0 {
                let v = self.data[self.pos as usize] as u32;
                self.pos -= 1;
                val |= v << i;
                self.size -= 1;
                i -= 8;
            }
        }

        tmp = val >> 24;
        bits = 8 - ((self.unstuff != 0 && (((val >> 24) & 0x7F) == 0x7F)) as u32);
        unstuff = ((val >> 24) > 0x8F) as i32;

        tmp |= ((val >> 16) & 0xFF) << bits;
        bits += 8 - ((unstuff != 0 && (((val >> 16) & 0x7F) == 0x7F)) as u32);
        unstuff = (((val >> 16) & 0xFF) > 0x8F) as i32;

        tmp |= ((val >> 8) & 0xFF) << bits;
        bits += 8 - ((unstuff != 0 && (((val >> 8) & 0x7F) == 0x7F)) as u32);
        unstuff = (((val >> 8) & 0xFF) > 0x8F) as i32;

        tmp |= (val & 0xFF) << bits;
        bits += 8 - ((unstuff != 0 && ((val & 0x7F) == 0x7F)) as u32);
        unstuff = ((val & 0xFF) > 0x8F) as i32;

        self.tmp |= (tmp as u64) << self.bits;
        self.bits += bits;
        self.unstuff = unstuff;
    }

    /// Original C function: `rev_init` (openjpeg/src/lib/openjp2/ht_dec.c:475).
    ///
    fn init(&mut self, data: &'a [u8], lcup: i32, scup: i32) {
        self.data = data;
        self.pos = (lcup - 2) as isize;
        self.size = scup - 2;

        let d = self.data[self.pos as usize] as u32;
        self.pos -= 1;
        self.tmp = (d >> 4) as u64;
        self.bits = 4 - ((self.tmp & 7) == 7) as u32;
        self.unstuff = ((d | 0xF) > 0x8F) as i32;

        let num = 1 + ((self.data.as_ptr() as isize + self.pos) & 0x3) as i32;
        let tnum = if num < self.size { num } else { self.size };
        for _ in 0..tnum {
            let d = self.data[self.pos as usize] as u64;
            self.pos -= 1;
            let d_bits = 8 - ((self.unstuff != 0 && ((d & 0x7F) == 0x7F)) as u32);
            self.tmp |= d << self.bits;
            self.bits += d_bits;
            self.unstuff = (d > 0x8F) as i32;
        }
        self.size -= tnum;
        self.read();
    }

    /// Original C function: `rev_fetch` (openjpeg/src/lib/openjp2/ht_dec.c:520).
    ///
    /// # Invariants
    /// The cursor must satisfy the same byte-buffer validity requirements as `rev_read`.
    pub fn fetch(&mut self) -> u32 {
        if self.bits < 32 {
            self.read();
            if self.bits < 32 {
                self.read();
            }
        }
        self.tmp as u32
    }

    /// Original C function: `rev_advance` (openjpeg/src/lib/openjp2/ht_dec.c:538).
    pub fn advance(&mut self, num_bits: u32) -> u32 {
        assert!(num_bits <= self.bits);
        self.tmp >>= num_bits;
        self.bits -= num_bits;
        self.tmp as u32
    }

    /// Original C function: `rev_read_mrp` (openjpeg/src/lib/openjp2/ht_dec.c:558).
    ///
    /// # Invariants
    /// `self.data` must point inside the reverse-readable MRP byte buffer described by `self.size`.
    pub fn read_mrp(&mut self) {
        let mut val = 0u32;
        let mut tmp;
        let mut bits;
        let mut unstuff;

        if self.bits > 32 {
            return;
        }
        if self.size > 3 {
            val = read_le_uint32(&self.data[(self.pos - 3) as usize..(self.pos + 1) as usize]);
            self.pos -= 4;
            self.size -= 4;
        } else if self.size > 0 {
            let mut i = 24;
            while self.size > 0 {
                let v = self.data[self.pos as usize] as u32;
                self.pos -= 1;
                val |= v << i;
                self.size -= 1;
                i -= 8;
            }
        }

        tmp = val >> 24;
        bits = 8 - ((self.unstuff != 0 && (((val >> 24) & 0x7F) == 0x7F)) as u32);
        unstuff = ((val >> 24) > 0x8F) as i32;

        tmp |= ((val >> 16) & 0xFF) << bits;
        bits += 8 - ((unstuff != 0 && (((val >> 16) & 0x7F) == 0x7F)) as u32);
        unstuff = (((val >> 16) & 0xFF) > 0x8F) as i32;

        tmp |= ((val >> 8) & 0xFF) << bits;
        bits += 8 - ((unstuff != 0 && (((val >> 8) & 0x7F) == 0x7F)) as u32);
        unstuff = (((val >> 8) & 0xFF) > 0x8F) as i32;

        tmp |= (val & 0xFF) << bits;
        bits += 8 - ((unstuff != 0 && ((val & 0x7F) == 0x7F)) as u32);
        unstuff = ((val & 0xFF) > 0x8F) as i32;

        self.tmp |= (tmp as u64) << self.bits;
        self.bits += bits;
        self.unstuff = unstuff;
    }

    /// Original C function: `rev_init_mrp` (openjpeg/src/lib/openjp2/ht_dec.c:627).
    ///
    fn init_mrp(&mut self, data: &'a [u8], lcup: i32, len2: i32) {
        self.data = data;
        self.pos = (lcup + len2 - 1) as isize;
        self.size = len2;
        self.unstuff = 1;
        self.bits = 0;
        self.tmp = 0;

        let num = 1 + ((self.data.as_ptr() as isize + self.pos) & 0x3) as i32;
        for _ in 0..num {
            let d = if self.size > 0 {
                let d = self.data[self.pos as usize] as u64;
                self.pos -= 1;
                d
            } else {
                0
            };
            self.size -= 1;
            let d_bits = 8 - ((self.unstuff != 0 && ((d & 0x7F) == 0x7F)) as u32);
            self.tmp |= d << self.bits;
            self.bits += d_bits;
            self.unstuff = (d > 0x8F) as i32;
        }
        self.read_mrp();
    }

    /// Original C function: `rev_fetch_mrp` (openjpeg/src/lib/openjp2/ht_dec.c:665).
    ///
    /// # Invariants
    /// The cursor must satisfy the same byte-buffer validity requirements as `rev_read_mrp`.
    pub fn fetch_mrp(&mut self) -> u32 {
        if self.bits < 32 {
            self.read_mrp();
            if self.bits < 32 {
                self.read_mrp();
            }
        }
        self.tmp as u32
    }

    /// Original C function: `rev_advance_mrp` (openjpeg/src/lib/openjp2/ht_dec.c:683).
    pub fn advance_mrp(&mut self, num_bits: u32) -> u32 {
        assert!(num_bits <= self.bits);
        self.tmp >>= num_bits;
        self.bits -= num_bits;
        self.tmp as u32
    }
}

/// Original C function: `decode_init_uvlc` (openjpeg/src/lib/openjp2/ht_dec.c:703).
pub fn decode_init_uvlc(mut vlc: u32, mode: u32) -> (u32, [u32; 2]) {
    const DEC: [u8; 8] = [
        3 | (5 << 2) | (5 << 5),
        1 | (1 << 5),
        2 | (2 << 5),
        1 | (1 << 5),
        3 | (1 << 2) | (3 << 5),
        1 | (1 << 5),
        2 | (2 << 5),
        1 | (1 << 5),
    ];

    let mut consumed_bits = 0;
    let mut u = [0; 2];
    if mode == 0 {
        u[0] = 1;
        u[1] = 1;
    } else if mode <= 2 {
        let mut d = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d & 0x3;
        consumed_bits += d & 0x3;

        let suffix_len = (d >> 2) & 0x7;
        consumed_bits += suffix_len;

        d = (d >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        u[0] = if mode == 1 { d + 1 } else { 1 };
        u[1] = if mode == 1 { 1 } else { d + 1 };
    } else if mode == 3 {
        let mut d1 = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d1 & 0x3;
        consumed_bits += d1 & 0x3;

        if (d1 & 0x3) > 2 {
            u[1] = (vlc & 1) + 1 + 1;
            consumed_bits += 1;
            vlc >>= 1;

            let suffix_len = (d1 >> 2) & 0x7;
            consumed_bits += suffix_len;
            d1 = (d1 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
            u[0] = d1 + 1;
        } else {
            let mut d2 = DEC[(vlc & 0x7) as usize] as u32;
            vlc >>= d2 & 0x3;
            consumed_bits += d2 & 0x3;

            let suffix_len = (d1 >> 2) & 0x7;
            consumed_bits += suffix_len;

            d1 = (d1 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
            u[0] = d1 + 1;
            vlc >>= suffix_len;

            let suffix_len = (d2 >> 2) & 0x7;
            consumed_bits += suffix_len;

            d2 = (d2 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
            u[1] = d2 + 1;
        }
    } else if mode == 4 {
        let mut d1 = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d1 & 0x3;
        consumed_bits += d1 & 0x3;

        let mut d2 = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d2 & 0x3;
        consumed_bits += d2 & 0x3;

        let suffix_len = (d1 >> 2) & 0x7;
        consumed_bits += suffix_len;

        d1 = (d1 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        u[0] = d1 + 3;
        vlc >>= suffix_len;

        let suffix_len = (d2 >> 2) & 0x7;
        consumed_bits += suffix_len;

        d2 = (d2 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        u[1] = d2 + 3;
    }
    (consumed_bits, u)
}

/// Original C function: `decode_noninit_uvlc` (openjpeg/src/lib/openjp2/ht_dec.c:816).
pub fn decode_noninit_uvlc(mut vlc: u32, mode: u32) -> (u32, [u32; 2]) {
    const DEC: [u8; 8] = [
        3 | (5 << 2) | (5 << 5),
        1 | (1 << 5),
        2 | (2 << 5),
        1 | (1 << 5),
        3 | (1 << 2) | (3 << 5),
        1 | (1 << 5),
        2 | (2 << 5),
        1 | (1 << 5),
    ];

    let mut consumed_bits = 0;
    let mut u = [0; 2];
    if mode == 0 {
        u[0] = 1;
        u[1] = 1;
    } else if mode <= 2 {
        let mut d = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d & 0x3;
        consumed_bits += d & 0x3;

        let suffix_len = (d >> 2) & 0x7;
        consumed_bits += suffix_len;

        d = (d >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        u[0] = if mode == 1 { d + 1 } else { 1 };
        u[1] = if mode == 1 { 1 } else { d + 1 };
    } else if mode == 3 {
        let mut d1 = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d1 & 0x3;
        consumed_bits += d1 & 0x3;

        let mut d2 = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d2 & 0x3;
        consumed_bits += d2 & 0x3;

        let suffix_len = (d1 >> 2) & 0x7;
        consumed_bits += suffix_len;

        d1 = (d1 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        u[0] = d1 + 1;
        vlc >>= suffix_len;

        let suffix_len = (d2 >> 2) & 0x7;
        consumed_bits += suffix_len;

        d2 = (d2 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        u[1] = d2 + 1;
    }
    (consumed_bits, u)
}

impl<'a> frwd_struct<'a> {
    /// Original C function: `frwd_read` (openjpeg/src/lib/openjp2/ht_dec.c:912).
    pub fn read(&mut self) {
        assert!(self.bits <= 32);

        let mut val;
        if self.size > 3 {
            val = read_le_uint32(&self.data[self.pos..self.pos + 4]);
            self.pos += 4;
            self.size -= 4;
        } else if self.size > 0 {
            let mut i = 0;
            val = if self.x != 0 { 0xFFFF_FFFF } else { 0 };
            while self.size > 0 {
                let v = self.data[self.pos] as u32;
                self.pos += 1;
                let m = !(0xFFu32 << i);
                val = (val & m) | (v << i);
                self.size -= 1;
                i += 8;
            }
        } else {
            val = if self.x != 0 { 0xFFFF_FFFF } else { 0 };
        }

        let mut bits = 8 - (self.unstuff != 0) as u32;
        let mut t = val & 0xFF;
        let mut unstuff = ((val & 0xFF) == 0xFF) as i32;

        t |= ((val >> 8) & 0xFF) << bits;
        bits += 8 - (unstuff != 0) as u32;
        unstuff = (((val >> 8) & 0xFF) == 0xFF) as i32;

        t |= ((val >> 16) & 0xFF) << bits;
        bits += 8 - (unstuff != 0) as u32;
        unstuff = (((val >> 16) & 0xFF) == 0xFF) as i32;

        t |= ((val >> 24) & 0xFF) << bits;
        bits += 8 - (unstuff != 0) as u32;
        self.unstuff = (((val >> 24) & 0xFF) == 0xFF) as i32;

        self.tmp |= (t as u64) << self.bits;
        self.bits += bits;
    }

    /// Original C function: `frwd_init` (openjpeg/src/lib/openjp2/ht_dec.c:971).
    fn init(&mut self, data: &'a [u8], x: u32) {
        self.data = data;
        self.pos = 0;
        self.tmp = 0;
        self.bits = 0;
        self.unstuff = 0;
        self.size = data.len() as i32;
        self.x = x;
        assert!(self.x == 0 || self.x == 0xFF);

        let num = 4 - ((self.data.as_ptr() as usize + self.pos) & 0x3) as i32;
        for _ in 0..num {
            let d = if self.size > 0 {
                let d = self.data[self.pos] as u64;
                self.pos += 1;
                d
            } else {
                self.x as u64
            };
            self.size -= 1;
            self.tmp |= d << self.bits;
            self.bits += 8 - (self.unstuff != 0) as u32;
            self.unstuff = ((d & 0xFF) == 0xFF) as i32;
        }
        self.read();
    }

    /// Original C function: `frwd_advance` (openjpeg/src/lib/openjp2/ht_dec.c:1007).
    pub fn advance(&mut self, num_bits: u32) {
        assert!(num_bits <= self.bits);
        self.tmp >>= num_bits;
        self.bits -= num_bits;
    }

    /// Original C function: `frwd_fetch` (openjpeg/src/lib/openjp2/ht_dec.c:1020).
    pub fn fetch(&mut self) -> u32 {
        if self.bits < 32 {
            self.read();
            if self.bits < 32 {
                self.read();
            }
        }
        self.tmp as u32
    }

    /// Decodes one HT cleanup-pass MagSgn sample for sample index `k` (0..=3)
    /// of a quad whose VLC quad-info is `qinf` and unsigned-magnitude bound is
    /// `u_q`, with `p` the number of bitplanes.
    ///
    /// This is the innermost, per-sample computation that the C cleanup loop
    /// (`opj_t1_ht_decode_cblk`) writes out by hand once per sample. Returns the
    /// packed 32-bit value to store at the sample position, together with `v_n`,
    /// which the caller still needs for the line-state (`E`) updates.
    ///
    /// # Invariants
    /// Same byte-buffer validity requirements as [`frwd_struct::fetch`].
    pub fn decode_mag_sample(&mut self, u_q: u32, qinf: u32, k: u32, p: u32) -> (u32, u32) {
        let ms_val = self.fetch();
        let m_n = u_q.wrapping_sub((qinf >> (12 + k)) & 1);
        self.advance(m_n);
        let mut v_n = ms_val & ((1u32 << m_n).wrapping_sub(1));
        v_n |= ((qinf & (0x100 << k)) >> (8 + k)) << m_n;
        v_n |= 1;
        let stored = (ms_val << 31) | v_n.wrapping_add(2) << p.wrapping_sub(1);
        (stored, v_n)
    }
}

/// Original C function: `opj_t1_allocate_buffers` (openjpeg/src/lib/openjp2/ht_dec.c:1039).
///
/// Returns `false` (instead of the C `assert`) for code-block dimensions
/// outside the limits of the standard (`w, h <= 1024`, `w * h <= 4096`).
#[must_use]
pub fn opj_t1_allocate_buffers(t1: &mut t1::T1, w: u32, h: u32) -> bool {
    if w > 1024 || h > 1024 || w * h > 4096 {
        return false;
    }

    let datasize = w * h;
    if datasize > t1.datasize {
        t1.data_storage = vec![0; datasize as usize];
        t1.data = t1.data_storage.as_mut_ptr();
        t1.datasize = datasize;
    }
    t1.data_storage[..datasize as usize].fill(0);
    t1.data = t1.data_storage.as_mut_ptr();

    let flagssize = 132u32 * size_of::<u32>() as u32 * 4u32 + 528u32;
    if flagssize > t1.flagssize {
        t1.flags_storage = vec![0; flagssize as usize];
    }
    t1.flagssize = flagssize;
    t1.flags_storage[..flagssize as usize].fill(0);

    t1.w = w;
    t1.h = h;
    true
}

/// Original C function: `opj_t1_ht_decode_cblk` (openjpeg/src/lib/openjp2/ht_dec.c:1132).
pub fn opj_t1_ht_decode_cblk(
    t1: &mut t1::T1,
    cblk: &mut tcd::opj_tcd_cblk_dec,
    orient: u32,
    roishift: u32,
    cblksty: u32,
    p_manager: NonNull<dyn event::EventReporter>,
    p_manager_mutex: thread::MutexHandle,
    check_pterm: bool,
) -> bool {
    let cblk: *mut tcd::opj_tcd_cblk_dec = cblk;
    // SAFETY / invariants of the raw-pointer code below:
    // * `decoded_data` (`t1.data`) holds `width * height` samples (allocated
    //   by `opj_t1_allocate_buffers`); every store into it is to a sample
    //   inside the code-block: the cleanup pass validates the VLC significance
    //   pattern against `locs` (rejecting samples outside the block), and the
    //   SPP/MRP passes only touch samples whose sigma/mbr bits are set, which
    //   are confined to the block via `locs`, `pattern` and the `end` column
    //   limits.
    // * Cursor pointers (`sp`, `dp`, ...) may step a few elements past the end
    //   of a row / the buffer without being dereferenced there, so all pointer
    //   arithmetic uses `wrapping_offset` (no in-bounds requirement).
    // * The sigma/mbr arrays (4 x 132 u32) and the line-state bytes after them
    //   live in `t1.flags_storage`, sized for width <= 1024.
    // * Bounds argument (all code-block sizes with `w, h <= 1024`,
    //   `w * h <= 4096`, including `w` or `h` < 4 and partial last stripes):
    //   - Cleanup: quad stores go to rows `y`, `y + 1` and columns `x..x+4`
    //     of `decoded_data`; `locs` clears the columns `>= width` and, when
    //     `y + 1 >= height`, the second row, and every store is guarded by a
    //     `qinf` significance bit (checked `& !locs == 0` before the stores)
    //     or a `locs` bit. `sip` / `sip_0` advance once per 8 columns
    //     (index <= 127 < 132); `lsp` reads/writes stay below byte
    //     `width / 2 + 3` of the line-state area (>= 8 KiB).
    //   - MagRef (rows `y - 4..y` resp. the last partial stripe): stores only
    //     where a sigma bit is set; sigma bits are only produced by the
    //     cleanup for in-block samples, and each sigma word is zeroed after
    //     its stripe's SPP and before the cleanup reuses it (buffers alternate
    //     per stripe; `opj_t1_allocate_buffers` zeroes them per block).
    //   - SigProp: candidate bits (`mbr`) come from dilating sigma and can
    //     name samples outside the block, but stores require a `new_sig` bit,
    //     which requires an `mbr` bit in a column `< end <= width - i` and,
    //     for the last stripe, a row inside `pattern`; stripes handled inside
    //     the main loop (`y - 8..y - 4` with `y <= height + 1`) lie wholly
    //     inside the block.
    //   - The sigma/mbr word walks read index `<= width / 8 + 1 <= 129`.
    //   - Shifts: `p` (= numbps minus the skipped HT sets, i.e.
    //     `mb + 1 - zero_bplanes`) is in `1..=31` (`zero_bplanes <= mb <= 30`),
    //     and `p >= 2` whenever `num_passes > 1`, so `p - 1` / `p - 2` shifts
    //     are in range; `U_q <= zero_bplanes + 1 <= 31` bounds `m_n`.
    // * The C `assert(dp[..] != 0)` / `assert(dp[..] == 0)` sanity checks of
    //   the SPP/MRP passes are compiled out in release C builds and can be
    //   violated by malformed codestreams, so they are not translated (an
    //   `assert!` would turn corrupt input into a panic).
    unsafe {
        let _ = orient;
        let _ = check_pterm;

        let mut vlc: rev_struct = rev_struct {
            data: &[],
            pos: 0,
            tmp: 0,
            bits: 0,
            size: 0,
            unstuff: 0,
        };
        let mut magsgn: frwd_struct = frwd_struct {
            data: &[],
            pos: 0,
            tmp: 0,
            bits: 0,
            unstuff: 0,
            size: 0,
            x: 0,
        };
        let mut sigprop: frwd_struct = frwd_struct {
            data: &[],
            pos: 0,
            tmp: 0,
            bits: 0,
            unstuff: 0,
            size: 0,
            x: 0,
        };
        let mut magref: rev_struct = rev_struct {
            data: &[],
            pos: 0,
            tmp: 0,
            bits: 0,
            size: 0,
            unstuff: 0,
        };
        let mut qinf: [u32; 2] = [0; 2];
        let stripe_causal: bool = cblksty & J2K_CCP_CBLKSTY_VSC != 0;
        if !opj_t1_allocate_buffers(
            t1,
            ((*cblk).x1.wrapping_sub((*cblk).x0)) as u32,
            ((*cblk).y1.wrapping_sub((*cblk).y0)) as u32,
        ) {
            return false;
        }
        if (*cblk).mb == 0 {
            return true;
        }
        let width: i32 = (*cblk).x1.wrapping_sub((*cblk).x0) as i32;
        let height: i32 = (*cblk).y1.wrapping_sub((*cblk).y0) as i32;
        // Empty code-block: nothing to decode. (The C cleanup pass would still
        // run its first-row loop and store into row 0 when `width > 0`, which
        // is out of bounds for a zero-height block.)
        if width <= 0 || height <= 0 {
            return true;
        }
        let zero_bplanes: u32 = (*cblk).mb.wrapping_add(1).wrapping_sub((*cblk).numbps);
        // ROI (RGN maxshift s): T.814 clause 6 has the HT magnitude bits
        // processed as in T.800, including its Annex H ROI transform, so the
        // code-block spans `mb + s` bit-planes (as `bpno_plus_one = roishift
        // + numbps` in the Part 1 decoder) and S_blk counts from their top;
        // the caller then applies the same ROI descaling as for Part 1
        // code-blocks. `zero_bplanes` (= S_blk + 1) is unaffected.
        let mb: u32 = (*cblk).mb.saturating_add(roishift);
        // Bounds-checked views of the chunk/segment tables filled by t2.
        let numchunks = ((*cblk).numchunks as usize).min((*cblk).chunks_storage.len());
        let chunks = &(&(*cblk).chunks_storage)[..numchunks];
        let numsegs = ((*cblk).numsegs as usize).min((*cblk).segs_storage.len());
        let segs_all: &[tcd::opj_tcd_seg] = &(*cblk).segs_storage;
        let segs = &segs_all[..numsegs];
        if numchunks == 0 {
            // No coded data (code-block not included, or flagged corrupted by
            // t2). The C code only returns early here when the code-block data
            // buffer is not mandatory (single-threaded); multi-threaded it
            // fails the whole decode on the "Invalid codeblock length" check
            // below. Leave the block zeroed in both cases.
            return true;
        }
        // Whole code-block length; reject overflowing (corrupt) chunk tables.
        // Kept below i32::MAX so the `as i32` casts of segment lengths below
        // are lossless.
        let cblk_len: u32 = match chunks
            .iter()
            .try_fold(0u32, |acc, chunk| acc.checked_add(chunk.len))
        {
            Some(len) if len <= i32::MAX as u32 => len,
            _ => {
                let _manager_guard = thread::lock_manager(p_manager_mutex);
                (*p_manager.as_ptr()).emit(
                    event::EventKind::Error,
                    "Malformed HT codeblock. Invalid codeblock length values.\n",
                );
                return false;
            }
        };
        let cblkdata: *mut u8 = if numchunks > 1 || t1.mustuse_cblkdatabuffer {
            if cblk_len as usize > t1.cblkdatabuffer.len() {
                t1.cblkdatabuffer.resize(cblk_len as usize, 0);
                t1.cblkdatabuffersize = cblk_len;
            }
            let mut off = 0usize;
            for chunk in chunks {
                let len = chunk.len as usize;
                // SAFETY: each chunk borrows `len` readable bytes of the tile
                // codestream buffer (set up by t2); `off + len <= cblk_len`.
                let src = core::slice::from_raw_parts(chunk.data, len);
                t1.cblkdatabuffer[off..off + len].copy_from_slice(src);
                off += len;
            }
            t1.cblkdatabuffer.as_mut_ptr()
        } else {
            // Single chunk: read it in place (only read, never written).
            chunks[0].data
        };
        // Select the HT set to decode (ITU-T T.814 | ISO/IEC 15444-15, Annex
        // B and 7.1.1). t2 lays the segments out as: segment 0 = 3*P0
        // placeholder passes + the first HT cleanup pass, then for each
        // further HT set a refinement segment (odd index: SigProp, MagRef)
        // and a cleanup segment (even index). Only one HT set is decoded; we
        // take the last one with a non-empty cleanup segment, which carries
        // the most precision (HT sets with a zero-length cleanup segment
        // only skip bit-planes, B.3 NOTE 2; Z_blk = 1 lets an encoder send
        // further cleanup passes without refinement bytes, B.3 NOTE 3).
        // Z_blk is 1 + the refinement passes if the set's refinement segment
        // is non-empty, else 1, and S_blk = P + P0 + S_skip, where S_skip is
        // the number of HT sets before the selected one (B.3): each skipped
        // placeholder or HT set lowers the cleanup bit-plane by one.
        // (OpenJPH applies the same P0 adjustment; Grok decodes the first
        // non-empty HT set instead of the last.)
        let mut set_skip: u32 = 0;
        let mut set_cleanup: usize = 0;
        if numsegs > 0 {
            if segs[0].len == 0 {
                // Only placeholder passes so far: no HT set, Z_blk = 0.
                return true;
            }
            set_skip = (segs[0].real_num_passes.max(1) - 1) / 3;
            let mut idx = 2usize;
            while idx < numsegs {
                if segs[idx].len != 0 {
                    set_cleanup = idx;
                }
                idx += 2;
            }
            set_skip = set_skip.saturating_add((set_cleanup / 2) as u32);
        }
        // Byte offset of the selected cleanup segment: the code-block data is
        // the concatenation of all segments, in order.
        let set_offset: u32 = match segs[..set_cleanup]
            .iter()
            .try_fold(0u32, |acc, seg| acc.checked_add(seg.len))
        {
            Some(off) if off <= cblk_len => off,
            _ => {
                let _manager_guard = thread::lock_manager(p_manager_mutex);
                (*p_manager.as_ptr()).emit(
                    event::EventKind::Error,
                    "Malformed HT codeblock. Invalid codeblock length values.\n",
                );
                return false;
            }
        };
        let cblk_len: u32 = cblk_len - set_offset;
        let coded_data: *mut u8 = cblkdata.wrapping_add(set_offset as usize);
        // S_blk adjustment: the cleanup bit-plane `p` drops and the planes
        // above it grow by one per skipped placeholder or HT set. Overflow
        // (corrupt pass counts) fails the `zero_bplanes > mb` check below.
        let zero_bplanes: u32 = zero_bplanes.saturating_add(set_skip);
        let numbps: u32 = (*cblk).numbps.wrapping_add(roishift).wrapping_sub(set_skip);
        // For sub-tile (region) decoding the samples go straight into the
        // code-block's own zeroed `width * height` buffer, which is what the
        // caller reads them from (as `opj_t1_decode_cblk` does for classic
        // code-blocks). The C code always decodes into `t1->data` here and
        // so returns all-zero code-blocks for HT region decoding.
        let decoded_data: *mut u32 = if (*cblk).decoded_data.is_null() {
            t1.data as *mut u32
        } else {
            (*cblk).decoded_data as *mut u32
        };
        // The selected set's cleanup pass, plus the passes of its refinement
        // segment if one has been received.
        let refinement = segs.get(set_cleanup + 1);
        let mut num_passes: u32 = if numsegs > 0 {
            1 + refinement.map_or(0, |seg| seg.real_num_passes)
        } else {
            0
        };
        let lengths1: u32 = if num_passes > 0 {
            segs[set_cleanup].len
        } else {
            0
        };
        let lengths2: u32 = if num_passes > 1 {
            refinement.map_or(0, |seg| seg.len)
        } else {
            0
        };
        let stride: i32 = width;
        let pflags: *mut u32 = t1.flags_storage.as_mut_ptr();
        let sigma1: *mut u32 = pflags;
        let sigma2: *mut u32 = sigma1.wrapping_offset(132);
        let mbr1: *mut u32 = sigma2.wrapping_offset(132);
        let mbr2: *mut u32 = mbr1.wrapping_offset(132);
        let mut sip: *mut u32 = sigma1;
        let mut sip_shift: u32 = 0;
        // A zero-length refinement segment means Z_blk = 1 (T.814 B.3): only
        // the cleanup pass is decoded. This is legitimate (B.3 NOTE 3), so
        // unlike C there is no "malformed" warning.
        if num_passes > 1 && lengths2 == 0 {
            num_passes = 1;
        }
        if num_passes > 3 {
            let _manager_guard = thread::lock_manager(p_manager_mutex);
            (*p_manager.as_ptr()).emit(
            event::EventKind::Error,
            &format!("We do not support more than 3 coding passes in an HT codeblock; This codeblocks has {num_passes} passes.\n"),
        );
            return false;
        }
        if mb > 30 {
            let _manager_guard = thread::lock_manager(p_manager_mutex);
            (*p_manager.as_ptr()).emit(
            event::EventKind::Error,
            &format!("32 bits are not enough to decode this codeblock, since the number of bitplane, {mb}, is larger than 30.\n"),
        );
            return false;
        }
        // N_b = S_blk + 1 + z_n decoded magnitude bits (T.814 7.6) cannot
        // exceed the M_b bit-planes of the sub-band (T.800 E.1; plus the ROI
        // shift): S_blk >= M_b is an error, and with S_blk = M_b - 1 the
        // refinement passes (z_n = 1) would code a bit-plane below the LSB,
        // so only the cleanup pass is decoded. (OpenJPH, which works in a
        // fixed 31-bit word, decodes both into fractional bit-planes.)
        if zero_bplanes > mb {
            let _manager_guard = thread::lock_manager(p_manager_mutex);
            (*p_manager.as_ptr()).emit(
            event::EventKind::Error,
            &format!("Malformed HT codeblock. Decoding this codeblock is stopped. There are {zero_bplanes} zero bitplanes in {mb} bitplanes.\n"),
        );
            return false;
        } else if zero_bplanes == mb && num_passes > 1 {
            // Emit the warning exactly once, process-wide. `swap` returning false
            // means this is the first thread to reach here.
            if !ONLY_CLEANUP_PASS_IS_DECODED.swap(true, Ordering::Relaxed) {
                let _manager_guard = thread::lock_manager(p_manager_mutex);
                (*p_manager.as_ptr()).emit(
                event::EventKind::Warning,
                &format!("Malformed HT codeblock. When the number of zero planes bitplanes is equal to the number of bitplanes, only the cleanup pass makes sense, but we have {num_passes} passes in this codeblock. Therefore, only the cleanup pass will be decoded. This message will not be displayed again.\n"),
            );
            }
            num_passes = 1;
        }
        let p: u32 = numbps;
        let zero_bplanes_p1: u32 = zero_bplanes.wrapping_add(1);
        // `checked_add`: a wrapping sum would pass this check and later yield
        // an inverted slice range.
        if lengths1 < 2
            || lengths1 > cblk_len
            || lengths1.checked_add(lengths2).is_none_or(|l| l > cblk_len)
        {
            let _manager_guard = thread::lock_manager(p_manager_mutex);
            (*p_manager.as_ptr()).emit(
                event::EventKind::Error,
                "Malformed HT codeblock. Invalid codeblock length values.
",
            );
            return false;
        }
        let lcup: i32 = lengths1 as i32;
        let scup: i32 = ((*coded_data.wrapping_offset((lcup - 1) as isize) as i32) << 4)
            + (*coded_data.wrapping_offset((lcup - 2) as isize) as i32 & 0xf);
        if scup < 2 || scup > lcup || scup > 4079 {
            let _manager_guard = thread::lock_manager(p_manager_mutex);
            (*p_manager.as_ptr()).emit(
            event::EventKind::Error,
            "Malformed HT codeblock. One of the following condition is not met: 2 <= Scup <= min(Lcup, 4079)
",
        );
            return false;
        }
        // The codestream buffer is read-only input; all bit-readers share it.
        let coded_data_slice: &[u8] = core::slice::from_raw_parts(coded_data, cblk_len as usize);
        let mut mel = match dec_mel::init(coded_data_slice, lcup, scup) {
            Ok(mel) => mel,
            Err(_) => {
                let _manager_guard = thread::lock_manager(p_manager_mutex);
                (*p_manager.as_ptr()).emit(
                    event::EventKind::Error,
                    "Malformed HT codeblock. Incorrect MEL segment sequence.
",
                );
                return false;
            }
        };
        vlc.init(coded_data_slice, lcup, scup);
        magsgn.init(&coded_data_slice[..(lcup - scup) as usize], 0xff);
        if num_passes > 1 {
            sigprop.init(
                &coded_data_slice[lengths1 as usize..lengths1.wrapping_add(lengths2) as usize],
                0,
            );
        }
        if num_passes > 2 {
            magref.init_mrp(coded_data_slice, lengths1 as i32, lengths2 as i32);
        }
        let line_state: *mut u8 = mbr2.wrapping_offset(132) as *mut u8;
        let mut lsp: *mut u8 = line_state;
        *lsp.wrapping_offset(0) = 0;
        let mut run: i32 = mel.get_run();
        qinf[1] = 0;
        qinf[0] = qinf[1];
        let mut c_q: u32 = 0;
        let mut sp: *mut u32 = decoded_data;
        let mut x: i32 = 0_i32;
        while x < width {
            let mut v_n: u32;
            let mut locs: u32;
            let mut vlc_val: u32 = vlc.fetch();
            qinf[0] = VLC_TBL0[(c_q << 7 | vlc_val & 0x7f) as usize] as u32;
            if c_q == 0 {
                run -= 2;
                qinf[0] = if run == -(1) { qinf[0] } else { 0 };
                if run < 0 {
                    run = mel.get_run();
                }
            }
            c_q = (qinf[0] & 0x10) >> 4 | (qinf[0] & 0xe0) >> 5;
            vlc_val = vlc.advance(qinf[0] & 0x7);
            *sip |= ((qinf[0] & 0x30) >> 4 | (qinf[0] & 0xc0) >> 2) << sip_shift;
            qinf[1] = 0;
            if (x + 2) < width {
                qinf[1] = VLC_TBL0[(c_q << 7 | vlc_val & 0x7f) as usize] as u32;
                if c_q == 0 {
                    run -= 2;
                    qinf[1] = if run == -(1) { qinf[1] } else { 0 };
                    if run < 0 {
                        run = mel.get_run();
                    }
                }
                c_q = (qinf[1] & 0x10) >> 4 | (qinf[1] & 0xe0) >> 5;
                vlc_val = vlc.advance(qinf[1] & 0x7);
            }
            *sip |= (qinf[1] & 0x30 | (qinf[1] & 0xc0) << 2) << (4u32).wrapping_add(sip_shift);
            sip = sip.wrapping_offset((if x & 0x7 != 0 { 1 } else { 0 }) as isize);
            sip_shift ^= 0x10;
            let mut uvlc_mode = (qinf[0] & 0x8) >> 3 | (qinf[1] & 0x8) >> 2;
            if uvlc_mode == 3 {
                run -= 2;
                uvlc_mode =
                    uvlc_mode.wrapping_add((if run == -(1) { 1 } else { 0 }) as u32) as u32 as u32;
                if run < 0 {
                    run = mel.get_run();
                }
            }
            let (consumed_bits, U_q) = decode_init_uvlc(vlc_val, uvlc_mode);
            if U_q[0] > zero_bplanes_p1 || U_q[1] > zero_bplanes_p1 {
                let _manager_guard = thread::lock_manager(p_manager_mutex);
                (*p_manager.as_ptr()).emit(
                event::EventKind::Error,
                "Malformed HT codeblock. Decoding this codeblock is stopped. U_q is larger than zero bitplanes + 1 
",
            );
                return false;
            }
            vlc.advance(consumed_bits);
            locs = 0xff;
            if x + 4 > width {
                locs >>= (x + 4 - width) << 1;
            }
            locs = if height > 1 { locs } else { locs & 0x55 };
            if ((qinf[0] & 0xf0) >> 4 | qinf[1] & 0xf0) & !locs != 0 {
                let _manager_guard = thread::lock_manager(p_manager_mutex);
                (*p_manager.as_ptr()).emit(
                event::EventKind::Error,
                "Malformed HT codeblock. VLC code produces significant samples outside the codeblock area.
",
            );
                return false;
            }
            if qinf[0] & 0x10 != 0 {
                let (stored, _) = magsgn.decode_mag_sample(U_q[0], qinf[0], 0, p);
                *sp.wrapping_offset(0) = stored;
            } else if locs & 0x1 != 0 {
                *sp.wrapping_offset(0) = 0;
            }
            if qinf[0] & 0x20 != 0 {
                let (stored, vn) = magsgn.decode_mag_sample(U_q[0], qinf[0], 1, p);
                *sp.wrapping_offset(stride as isize) = stored;
                v_n = vn;
                let t = (*lsp.wrapping_offset(0) as i32 & 0x7f) as u32;
                v_n = (32u32).wrapping_sub(v_n.leading_zeros());
                *lsp.wrapping_offset(0) = (0x80 | (if t > v_n { t } else { v_n })) as u8;
            } else if locs & 0x2 != 0 {
                *sp.wrapping_offset(stride as isize) = 0;
            }
            lsp = lsp.wrapping_offset(1);
            sp = sp.wrapping_offset(1);
            if qinf[0] & 0x40 != 0 {
                let (stored, _) = magsgn.decode_mag_sample(U_q[0], qinf[0], 2, p);
                *sp.wrapping_offset(0) = stored;
            } else if locs & 0x4 != 0 {
                *sp.wrapping_offset(0) = 0;
            }
            *lsp.wrapping_offset(0) = 0;
            if qinf[0] & 0x80 != 0 {
                let (stored, vn) = magsgn.decode_mag_sample(U_q[0], qinf[0], 3, p);
                *sp.wrapping_offset(stride as isize) = stored;
                v_n = vn;
                *lsp.wrapping_offset(0) = (0x80 | (32u32).wrapping_sub(v_n.leading_zeros())) as u8;
            } else if locs & 0x8 != 0 {
                *sp.wrapping_offset(stride as isize) = 0;
            }
            sp = sp.wrapping_offset(1);
            if qinf[1] & 0x10 != 0 {
                let (stored, _) = magsgn.decode_mag_sample(U_q[1], qinf[1], 0, p);
                *sp.wrapping_offset(0) = stored;
            } else if locs & 0x10 != 0 {
                *sp.wrapping_offset(0) = 0;
            }
            if qinf[1] & 0x20 != 0 {
                let (stored, vn) = magsgn.decode_mag_sample(U_q[1], qinf[1], 1, p);
                *sp.wrapping_offset(stride as isize) = stored;
                v_n = vn;
                let t_0 = (*lsp.wrapping_offset(0) as i32 & 0x7f) as u32;
                v_n = (32u32).wrapping_sub(v_n.leading_zeros());
                *lsp.wrapping_offset(0) = (0x80 | (if t_0 > v_n { t_0 } else { v_n })) as u8;
            } else if locs & 0x20 != 0 {
                *sp.wrapping_offset(stride as isize) = 0;
            }
            lsp = lsp.wrapping_offset(1);
            sp = sp.wrapping_offset(1);
            if qinf[1] & 0x40 != 0 {
                let (stored, _) = magsgn.decode_mag_sample(U_q[1], qinf[1], 2, p);
                *sp.wrapping_offset(0) = stored;
            } else if locs & 0x40 != 0 {
                *sp.wrapping_offset(0) = 0;
            }
            *lsp.wrapping_offset(0) = 0;
            if qinf[1] & 0x80 != 0 {
                let (stored, vn) = magsgn.decode_mag_sample(U_q[1], qinf[1], 3, p);
                *sp.wrapping_offset(stride as isize) = stored;
                v_n = vn;
                *lsp.wrapping_offset(0) = (0x80 | (32u32).wrapping_sub(v_n.leading_zeros())) as u8;
            } else if locs & 0x80 != 0 {
                *sp.wrapping_offset(stride as isize) = 0;
            }
            sp = sp.wrapping_offset(1);
            x += 4;
        }
        let mut y: i32 = 2_i32;
        while y < height {
            sip_shift ^= 0x2;
            sip_shift &= 0xffffffef;
            let mut sip_0: *mut u32 = if y & 0x4 != 0 { sigma2 } else { sigma1 };
            lsp = line_state;
            let mut ls0: u8 = *lsp.wrapping_offset(0);
            *lsp.wrapping_offset(0) = 0;
            sp = decoded_data.wrapping_offset((y * stride) as isize);
            c_q = 0;
            let mut x_0: i32 = 0_i32;
            while x_0 < width {
                let mut v_n_0: u32;
                let mut locs_0: u32;
                c_q |= (ls0 as i32 >> 7) as u32;
                c_q |= (*lsp.wrapping_offset(1) as i32 >> 5 & 0x4) as u32;
                let mut vlc_val: u32 = vlc.fetch();
                qinf[0] = VLC_TBL1[(c_q << 7 | vlc_val & 0x7f) as usize] as u32;
                if c_q == 0 {
                    run -= 2;
                    qinf[0] = if run == -(1) { qinf[0] } else { 0 };
                    if run < 0 {
                        run = mel.get_run();
                    }
                }
                c_q = (qinf[0] & 0x40) >> 5 | (qinf[0] & 0x80) >> 6;
                vlc_val = vlc.advance(qinf[0] & 0x7);
                *sip_0 |= ((qinf[0] & 0x30) >> 4 | (qinf[0] & 0xc0) >> 2) << sip_shift;
                qinf[1] = 0;
                if (x_0 + 2) < width {
                    c_q |= (*lsp.wrapping_offset(1) as i32 >> 7) as u32;
                    c_q |= (*lsp.wrapping_offset(2) as i32 >> 5 & 0x4) as u32;
                    qinf[1] = VLC_TBL1[(c_q << 7 | vlc_val & 0x7f) as usize] as u32;
                    if c_q == 0 {
                        run -= 2;
                        qinf[1] = if run == -(1) { qinf[1] } else { 0 };
                        if run < 0 {
                            run = mel.get_run();
                        }
                    }
                    c_q = (qinf[1] & 0x40) >> 5 | (qinf[1] & 0x80) >> 6;
                    vlc_val = vlc.advance(qinf[1] & 0x7);
                }
                *sip_0 |=
                    (qinf[1] & 0x30 | (qinf[1] & 0xc0) << 2) << (4u32).wrapping_add(sip_shift);
                sip_0 = sip_0.wrapping_offset((if x_0 & 0x7 != 0 { 1 } else { 0 }) as isize);
                sip_shift ^= 0x10;
                let uvlc_mode_0 = (qinf[0] & 0x8) >> 3 | (qinf[1] & 0x8) >> 2;
                let (consumed_bits_0, mut U_q_0) = decode_noninit_uvlc(vlc_val, uvlc_mode_0);
                vlc.advance(consumed_bits_0);
                if qinf[0] & 0xf0 & (qinf[0] & 0xf0).wrapping_sub(1) != 0 {
                    let mut E: u32 = ls0 as u32 & 0x7f;
                    E = if E > *lsp.wrapping_offset(1) as u32 & 0x7f {
                        E
                    } else {
                        *lsp.wrapping_offset(1) as u32 & 0x7f
                    };
                    U_q_0[0] = U_q_0[0].wrapping_add(if E > 2 { E.wrapping_sub(2) } else { 0 });
                }
                if qinf[1] & 0xf0 & (qinf[1] & 0xf0).wrapping_sub(1) != 0 {
                    let mut E_0: u32 = *lsp.wrapping_offset(1) as u32 & 0x7f;
                    E_0 = if E_0 > *lsp.wrapping_offset(2) as u32 & 0x7f {
                        E_0
                    } else {
                        *lsp.wrapping_offset(2) as u32 & 0x7f
                    };
                    U_q_0[1] = U_q_0[1].wrapping_add(if E_0 > 2 { E_0.wrapping_sub(2) } else { 0 });
                }
                if U_q_0[0] > zero_bplanes_p1 || U_q_0[1] > zero_bplanes_p1 {
                    let _manager_guard = thread::lock_manager(p_manager_mutex);
                    (*p_manager.as_ptr()).emit(
                    event::EventKind::Error,
                    "Malformed HT codeblock. Decoding this codeblock is stopped. U_q islarger than bitplanes + 1 
",
                );
                    return false;
                }
                ls0 = *lsp.wrapping_offset(2);
                let fresh14 = &mut *lsp.wrapping_offset(2);
                *fresh14 = 0;
                *lsp.wrapping_offset(1) = *fresh14;
                locs_0 = 0xff;
                if x_0 + 4 > width {
                    locs_0 >>= (x_0 + 4 - width) << 1;
                }
                locs_0 = if y + 2 <= height {
                    locs_0
                } else {
                    locs_0 & 0x55
                };
                if ((qinf[0] & 0xf0) >> 4 | qinf[1] & 0xf0) & !locs_0 != 0 {
                    let _manager_guard = thread::lock_manager(p_manager_mutex);
                    (*p_manager.as_ptr()).emit(
                    event::EventKind::Error,
                    "Malformed HT codeblock. VLC code produces significant samples outside the codeblock area.
",
                );
                    return false;
                }
                if qinf[0] & 0x10 != 0 {
                    let (stored, _) = magsgn.decode_mag_sample(U_q_0[0], qinf[0], 0, p);
                    *sp.wrapping_offset(0) = stored;
                } else if locs_0 & 0x1 != 0 {
                    *sp.wrapping_offset(0) = 0;
                }
                if qinf[0] & 0x20 != 0 {
                    let (stored, vn) = magsgn.decode_mag_sample(U_q_0[0], qinf[0], 1, p);
                    *sp.wrapping_offset(stride as isize) = stored;
                    v_n_0 = vn;
                    let t_1 = (*lsp.wrapping_offset(0) as i32 & 0x7f) as u32;
                    v_n_0 = (32u32).wrapping_sub(v_n_0.leading_zeros());
                    *lsp.wrapping_offset(0) =
                        (0x80 | (if t_1 > v_n_0 { t_1 } else { v_n_0 })) as u8;
                } else if locs_0 & 0x2 != 0 {
                    *sp.wrapping_offset(stride as isize) = 0;
                }
                lsp = lsp.wrapping_offset(1);
                sp = sp.wrapping_offset(1);
                if qinf[0] & 0x40 != 0 {
                    let (stored, _) = magsgn.decode_mag_sample(U_q_0[0], qinf[0], 2, p);
                    *sp.wrapping_offset(0) = stored;
                } else if locs_0 & 0x4 != 0 {
                    *sp.wrapping_offset(0) = 0;
                }
                if qinf[0] & 0x80 != 0 {
                    let (stored, vn) = magsgn.decode_mag_sample(U_q_0[0], qinf[0], 3, p);
                    *sp.wrapping_offset(stride as isize) = stored;
                    v_n_0 = vn;
                    *lsp.wrapping_offset(0) =
                        (0x80 | (32u32).wrapping_sub(v_n_0.leading_zeros())) as u8;
                } else if locs_0 & 0x8 != 0 {
                    *sp.wrapping_offset(stride as isize) = 0;
                }
                sp = sp.wrapping_offset(1);
                if qinf[1] & 0x10 != 0 {
                    let (stored, _) = magsgn.decode_mag_sample(U_q_0[1], qinf[1], 0, p);
                    *sp.wrapping_offset(0) = stored;
                } else if locs_0 & 0x10 != 0 {
                    *sp.wrapping_offset(0) = 0;
                }
                if qinf[1] & 0x20 != 0 {
                    let (stored, vn) = magsgn.decode_mag_sample(U_q_0[1], qinf[1], 1, p);
                    *sp.wrapping_offset(stride as isize) = stored;
                    v_n_0 = vn;
                    let t_2 = (*lsp.wrapping_offset(0) as i32 & 0x7f) as u32;
                    v_n_0 = (32u32).wrapping_sub(v_n_0.leading_zeros());
                    *lsp.wrapping_offset(0) =
                        (0x80 | (if t_2 > v_n_0 { t_2 } else { v_n_0 })) as u8;
                } else if locs_0 & 0x20 != 0 {
                    *sp.wrapping_offset(stride as isize) = 0;
                }
                lsp = lsp.wrapping_offset(1);
                sp = sp.wrapping_offset(1);
                if qinf[1] & 0x40 != 0 {
                    let (stored, _) = magsgn.decode_mag_sample(U_q_0[1], qinf[1], 2, p);
                    *sp.wrapping_offset(0) = stored;
                } else if locs_0 & 0x40 != 0 {
                    *sp.wrapping_offset(0) = 0;
                }
                if qinf[1] & 0x80 != 0 {
                    let (stored, vn) = magsgn.decode_mag_sample(U_q_0[1], qinf[1], 3, p);
                    *sp.wrapping_offset(stride as isize) = stored;
                    v_n_0 = vn;
                    *lsp.wrapping_offset(0) =
                        (0x80 | (32u32).wrapping_sub(v_n_0.leading_zeros())) as u8;
                } else if locs_0 & 0x80 != 0 {
                    *sp.wrapping_offset(stride as isize) = 0;
                }
                sp = sp.wrapping_offset(1);
                x_0 += 4;
            }
            y += 2;
            if num_passes > 1 && y & 3 == 0 {
                if num_passes > 2 {
                    let mut cur_sig: *mut u32 = if y & 0x4 != 0 { sigma1 } else { sigma2 };
                    let dpp: *mut u32 = decoded_data.wrapping_offset(((y - 4) * stride) as isize);
                    let half: u32 = (1) << p.wrapping_sub(2);
                    let mut i_1: i32 = 0_i32;
                    while i_1 < width {
                        let mut cwd: u32 = magref.fetch_mrp();
                        let fresh15 = cur_sig;
                        cur_sig = cur_sig.wrapping_offset(1);
                        let sig: u32 = *fresh15;
                        let mut col_mask: u32 = 0xf;
                        let mut dp: *mut u32 = dpp.wrapping_offset(i_1 as isize);
                        if sig != 0 {
                            let mut j: i32 = 0;
                            while j < 8 {
                                if sig & col_mask != 0 {
                                    let mut sample_mask: u32 = 0x11111111 & col_mask;
                                    if sig & sample_mask != 0 {
                                        let sym: u32 = cwd & 1;
                                        let fresh16 = &mut *dp.wrapping_offset(0);
                                        *fresh16 ^= (1u32).wrapping_sub(sym) << p.wrapping_sub(1);
                                        let fresh17 = &mut *dp.wrapping_offset(0);
                                        *fresh17 |= half;
                                        cwd >>= 1;
                                    }
                                    sample_mask = sample_mask.wrapping_add(sample_mask);
                                    if sig & sample_mask != 0 {
                                        let sym_0: u32 = cwd & 1;
                                        let fresh18 = &mut *dp.wrapping_offset(stride as isize);
                                        *fresh18 ^= (1u32).wrapping_sub(sym_0) << p.wrapping_sub(1);
                                        let fresh19 = &mut *dp.wrapping_offset(stride as isize);
                                        *fresh19 |= half;
                                        cwd >>= 1;
                                    }
                                    sample_mask = sample_mask.wrapping_add(sample_mask);
                                    if sig & sample_mask != 0 {
                                        let sym_1: u32 = cwd & 1;
                                        let fresh20 =
                                            &mut *dp.wrapping_offset((2 * stride) as isize);
                                        *fresh20 ^= (1u32).wrapping_sub(sym_1) << p.wrapping_sub(1);
                                        let fresh21 =
                                            &mut *dp.wrapping_offset((2 * stride) as isize);
                                        *fresh21 |= half;
                                        cwd >>= 1;
                                    }
                                    sample_mask = sample_mask.wrapping_add(sample_mask);
                                    if sig & sample_mask != 0 {
                                        let sym_2: u32 = cwd & 1;
                                        let fresh22 =
                                            &mut *dp.wrapping_offset((3 * stride) as isize);
                                        *fresh22 ^= (1u32).wrapping_sub(sym_2) << p.wrapping_sub(1);
                                        let fresh23 =
                                            &mut *dp.wrapping_offset((3 * stride) as isize);
                                        *fresh23 |= half;
                                        cwd >>= 1;
                                    }
                                }
                                col_mask <<= 4;
                                j += 1;
                                dp = dp.wrapping_offset(1);
                            }
                        }
                        magref.advance_mrp(sig.count_ones());
                        i_1 += 8;
                    }
                }
                if y >= 4 {
                    let mut sig_0: *mut u32 = if y & 0x4 != 0 { sigma1 } else { sigma2 };
                    let mut mbr: *mut u32 = if y & 0x4 != 0 { mbr1 } else { mbr2 };
                    let mut prev: u32 = 0;
                    let mut i_2: i32 = 0_i32;
                    while i_2 < width {
                        *mbr.wrapping_offset(0) = *sig_0.wrapping_offset(0);
                        let fresh24 = &mut *mbr.wrapping_offset(0);
                        *fresh24 |= prev >> 28;
                        let fresh25 = &mut *mbr.wrapping_offset(0);
                        *fresh25 |= *sig_0.wrapping_offset(0) << 4;
                        let fresh26 = &mut *mbr.wrapping_offset(0);
                        *fresh26 |= *sig_0.wrapping_offset(0) >> 4;
                        let fresh27 = &mut *mbr.wrapping_offset(0);
                        *fresh27 |= *sig_0.wrapping_offset(1) << 28;
                        prev = *sig_0.wrapping_offset(0);
                        let t_3: u32 = *mbr.wrapping_offset(0);
                        let mut z: u32 = *mbr.wrapping_offset(0);
                        z |= (t_3 & 0x77777777) << 1;
                        z |= (t_3 & 0xeeeeeeee) >> 1;
                        *mbr.wrapping_offset(0) = z & !*sig_0.wrapping_offset(0);
                        i_2 += 8;
                        mbr = mbr.wrapping_offset(1);
                        sig_0 = sig_0.wrapping_offset(1);
                    }
                }
                if y >= 8 {
                    let mut cur_sig_0: *mut u32 = if y & 0x4 != 0 { sigma2 } else { sigma1 };
                    let mut cur_mbr: *mut u32 = if y & 0x4 != 0 { mbr2 } else { mbr1 };
                    let mut nxt_sig: *mut u32 = if y & 0x4 != 0 { sigma1 } else { sigma2 };
                    let mut prev_0: u32 = 0;
                    let mut i_3: i32 = 0_i32;
                    while i_3 < width {
                        let mut t_4: u32 = *nxt_sig.wrapping_offset(0);
                        t_4 |= prev_0 >> 28;
                        t_4 |= *nxt_sig.wrapping_offset(0) << 4;
                        t_4 |= *nxt_sig.wrapping_offset(0) >> 4;
                        t_4 |= *nxt_sig.wrapping_offset(1) << 28;
                        prev_0 = *nxt_sig.wrapping_offset(0);
                        if !stripe_causal {
                            let fresh28 = &mut *cur_mbr.wrapping_offset(0);
                            *fresh28 |= (t_4 & 0x11111111) << 3;
                        }
                        let fresh29 = &mut *cur_mbr.wrapping_offset(0);
                        *fresh29 &= !*cur_sig_0.wrapping_offset(0);
                        i_3 += 8;
                        cur_mbr = cur_mbr.wrapping_offset(1);
                        cur_sig_0 = cur_sig_0.wrapping_offset(1);
                        nxt_sig = nxt_sig.wrapping_offset(1);
                    }
                    cur_sig_0 = if y & 0x4 != 0 { sigma2 } else { sigma1 };
                    cur_mbr = if y & 0x4 != 0 { mbr2 } else { mbr1 };
                    nxt_sig = if y & 0x4 != 0 { sigma1 } else { sigma2 };
                    let mut nxt_mbr: *mut u32 = if y & 0x4 != 0 { mbr1 } else { mbr2 };
                    let val_15: u32 = ((3) << p.wrapping_sub(2)) as u32;
                    i_3 = 0_i32;
                    while i_3 < width {
                        let mut mbr_0: u32 = *cur_mbr;
                        let mut new_sig: u32 = 0;
                        if mbr_0 != 0 {
                            let mut n: i32 = 0_i32;
                            while n < 8 {
                                let mut cwd_0: u32 = sigprop.fetch();
                                let mut cnt: u32 = 0;
                                let mut dp_0: *mut u32 =
                                    decoded_data.wrapping_offset(((y - 8) * stride) as isize);
                                dp_0 = dp_0.wrapping_offset((i_3 + n) as isize);
                                let mut col_mask_0: u32 = ((0xf) << (4 * n)) as u32;
                                let inv_sig: u32 = !*cur_sig_0.wrapping_offset(0);
                                let end: i32 = if n + 4 + i_3 < width {
                                    n + 4
                                } else {
                                    width - i_3
                                };
                                let mut j_0: i32 = n;
                                while j_0 < end {
                                    if col_mask_0 & mbr_0 != 0 {
                                        let mut sample_mask_0: u32 = 0x11111111 & col_mask_0;
                                        if mbr_0 & sample_mask_0 != 0 {
                                            if cwd_0 & 1 != 0 {
                                                new_sig |= sample_mask_0;
                                                let t_5: u32 = ((0x32) << (j_0 * 4)) as u32;
                                                mbr_0 |= t_5 & inv_sig;
                                            }
                                            cwd_0 >>= 1;
                                            cnt = cnt.wrapping_add(1);
                                        }
                                        sample_mask_0 = sample_mask_0.wrapping_add(sample_mask_0);
                                        if mbr_0 & sample_mask_0 != 0 {
                                            if cwd_0 & 1 != 0 {
                                                new_sig |= sample_mask_0;
                                                let t_6: u32 = ((0x74) << (j_0 * 4)) as u32;
                                                mbr_0 |= t_6 & inv_sig;
                                            }
                                            cwd_0 >>= 1;
                                            cnt = cnt.wrapping_add(1);
                                        }
                                        sample_mask_0 = sample_mask_0.wrapping_add(sample_mask_0);
                                        if mbr_0 & sample_mask_0 != 0 {
                                            if cwd_0 & 1 != 0 {
                                                new_sig |= sample_mask_0;
                                                let t_7: u32 = ((0xe8) << (j_0 * 4)) as u32;
                                                mbr_0 |= t_7 & inv_sig;
                                            }
                                            cwd_0 >>= 1;
                                            cnt = cnt.wrapping_add(1);
                                        }
                                        sample_mask_0 = sample_mask_0.wrapping_add(sample_mask_0);
                                        if mbr_0 & sample_mask_0 != 0 {
                                            if cwd_0 & 1 != 0 {
                                                new_sig |= sample_mask_0;
                                                let t_8: u32 = ((0xc0) << (j_0 * 4)) as u32;
                                                mbr_0 |= t_8 & inv_sig;
                                            }
                                            cwd_0 >>= 1;
                                            cnt = cnt.wrapping_add(1);
                                        }
                                    }
                                    j_0 += 1;
                                    dp_0 = dp_0.wrapping_offset(1);
                                    col_mask_0 <<= 4;
                                }
                                if new_sig & (0xffff) << (4 * n) != 0 {
                                    let mut dp_1: *mut u32 =
                                        decoded_data.wrapping_offset(((y - 8) * stride) as isize);
                                    dp_1 = dp_1.wrapping_offset((i_3 + n) as isize);
                                    let mut col_mask_1: u32 = ((0xf) << (4 * n)) as u32;
                                    let mut j_1: i32 = n;
                                    while j_1 < end {
                                        if col_mask_1 & new_sig != 0 {
                                            let mut sample_mask_1: u32 = 0x11111111 & col_mask_1;
                                            if new_sig & sample_mask_1 != 0 {
                                                let fresh30 = &mut *dp_1.wrapping_offset(0);
                                                *fresh30 |= (cwd_0 & 1) << 31 | val_15;
                                                cwd_0 >>= 1;
                                                cnt = cnt.wrapping_add(1);
                                            }
                                            sample_mask_1 =
                                                sample_mask_1.wrapping_add(sample_mask_1);
                                            if new_sig & sample_mask_1 != 0 {
                                                let fresh31 =
                                                    &mut *dp_1.wrapping_offset(stride as isize);
                                                *fresh31 |= (cwd_0 & 1) << 31 | val_15;
                                                cwd_0 >>= 1;
                                                cnt = cnt.wrapping_add(1);
                                            }
                                            sample_mask_1 =
                                                sample_mask_1.wrapping_add(sample_mask_1);
                                            if new_sig & sample_mask_1 != 0 {
                                                let fresh32 = &mut *dp_1
                                                    .wrapping_offset((2 * stride) as isize);
                                                *fresh32 |= (cwd_0 & 1) << 31 | val_15;
                                                cwd_0 >>= 1;
                                                cnt = cnt.wrapping_add(1);
                                            }
                                            sample_mask_1 =
                                                sample_mask_1.wrapping_add(sample_mask_1);
                                            if new_sig & sample_mask_1 != 0 {
                                                let fresh33 = &mut *dp_1
                                                    .wrapping_offset((3 * stride) as isize);
                                                *fresh33 |= (cwd_0 & 1) << 31 | val_15;
                                                cwd_0 >>= 1;
                                                cnt = cnt.wrapping_add(1);
                                            }
                                        }
                                        j_1 += 1;
                                        dp_1 = dp_1.wrapping_offset(1);
                                        col_mask_1 <<= 4;
                                    }
                                }
                                sigprop.advance(cnt);
                                if n == 4 {
                                    let mut t_9: u32 = new_sig >> 28;
                                    t_9 = t_9 | ((t_9 & 0xe) >> 1 | (t_9 & 7) << 1);
                                    let fresh34 = &mut *cur_mbr.wrapping_offset(1);
                                    *fresh34 |= t_9 & !*cur_sig_0.wrapping_offset(1);
                                }
                                n += 4;
                            }
                        }
                        new_sig |= *cur_sig_0.wrapping_offset(0);
                        let ux: u32 = (new_sig & 0x88888888) >> 3;
                        let tx: u32 = ux | ux << 4 | ux >> 4;
                        if i_3 > 0 {
                            let fresh35 = &mut *nxt_mbr.wrapping_offset(-1_isize);
                            *fresh35 |= ux << 28 & !*nxt_sig.wrapping_offset(-1_isize);
                        }
                        let fresh36 = &mut *nxt_mbr.wrapping_offset(0);
                        *fresh36 |= tx & !*nxt_sig.wrapping_offset(0);
                        let fresh37 = &mut *nxt_mbr.wrapping_offset(1);
                        *fresh37 |= ux >> 28 & !*nxt_sig.wrapping_offset(1);
                        i_3 += 8;
                        cur_sig_0 = cur_sig_0.wrapping_offset(1);
                        cur_mbr = cur_mbr.wrapping_offset(1);
                        nxt_sig = nxt_sig.wrapping_offset(1);
                        nxt_mbr = nxt_mbr.wrapping_offset(1);
                    }
                    cur_sig_0 = if y & 0x4 != 0 { sigma2 } else { sigma1 };
                    ptr::write_bytes(
                        cur_sig_0 as *mut u8,
                        0u8,
                        (((width as u32).wrapping_add(7) >> 3).wrapping_add(1) << 2) as usize,
                    );
                }
            }
        }
        if num_passes > 1 {
            if num_passes > 2 && (height & 3 == 1 || height & 3 == 2) {
                let mut cur_sig_1: *mut u32 = if height & 0x4 != 0 { sigma2 } else { sigma1 };
                let dpp_0: *mut u32 =
                    decoded_data.wrapping_offset(((height & 0xfffffc) * stride) as isize);
                let half_0: u32 = (1) << p.wrapping_sub(2);
                let mut i_4: i32 = 0_i32;
                while i_4 < width {
                    let mut cwd_1: u32 = magref.fetch_mrp();
                    let fresh38 = cur_sig_1;
                    cur_sig_1 = cur_sig_1.wrapping_offset(1);
                    let sig_1: u32 = *fresh38;
                    let mut col_mask_2: u32 = 0xf;
                    let mut dp_2: *mut u32 = dpp_0.wrapping_offset(i_4 as isize);
                    if sig_1 != 0 {
                        let mut j_2: i32 = 0;
                        while j_2 < 8 {
                            if sig_1 & col_mask_2 != 0 {
                                let mut sample_mask_2: u32 = 0x11111111 & col_mask_2;
                                if sig_1 & sample_mask_2 != 0 {
                                    let sym_3: u32 = cwd_1 & 1;
                                    let fresh39 = &mut *dp_2.wrapping_offset(0);
                                    *fresh39 ^= (1u32).wrapping_sub(sym_3) << p.wrapping_sub(1);
                                    let fresh40 = &mut *dp_2.wrapping_offset(0);
                                    *fresh40 |= half_0;
                                    cwd_1 >>= 1;
                                }
                                sample_mask_2 = sample_mask_2.wrapping_add(sample_mask_2);
                                if sig_1 & sample_mask_2 != 0 {
                                    let sym_4: u32 = cwd_1 & 1;
                                    let fresh41 = &mut *dp_2.wrapping_offset(stride as isize);
                                    *fresh41 ^= (1u32).wrapping_sub(sym_4) << p.wrapping_sub(1);
                                    let fresh42 = &mut *dp_2.wrapping_offset(stride as isize);
                                    *fresh42 |= half_0;
                                    cwd_1 >>= 1;
                                }
                                sample_mask_2 = sample_mask_2.wrapping_add(sample_mask_2);
                                if sig_1 & sample_mask_2 != 0 {
                                    let sym_5: u32 = cwd_1 & 1;
                                    let fresh43 = &mut *dp_2.wrapping_offset((2 * stride) as isize);
                                    *fresh43 ^= (1u32).wrapping_sub(sym_5) << p.wrapping_sub(1);
                                    let fresh44 = &mut *dp_2.wrapping_offset((2 * stride) as isize);
                                    *fresh44 |= half_0;
                                    cwd_1 >>= 1;
                                }
                                sample_mask_2 = sample_mask_2.wrapping_add(sample_mask_2);
                                if sig_1 & sample_mask_2 != 0 {
                                    let sym_6: u32 = cwd_1 & 1;
                                    let fresh45 = &mut *dp_2.wrapping_offset((3 * stride) as isize);
                                    *fresh45 ^= (1u32).wrapping_sub(sym_6) << p.wrapping_sub(1);
                                    let fresh46 = &mut *dp_2.wrapping_offset((3 * stride) as isize);
                                    *fresh46 |= half_0;
                                    cwd_1 >>= 1;
                                }
                            }
                            col_mask_2 <<= 4;
                            j_2 += 1;
                            dp_2 = dp_2.wrapping_offset(1);
                        }
                    }
                    magref.advance_mrp(sig_1.count_ones());
                    i_4 += 8;
                }
            }
            if height & 3 == 1 || height & 3 == 2 {
                let mut sig_2: *mut u32 = if height & 0x4 != 0 { sigma2 } else { sigma1 };
                let mut mbr_1: *mut u32 = if height & 0x4 != 0 { mbr2 } else { mbr1 };
                let mut prev_1: u32 = 0;
                let mut i_5: i32 = 0_i32;
                while i_5 < width {
                    *mbr_1.wrapping_offset(0) = *sig_2.wrapping_offset(0);
                    let fresh47 = &mut *mbr_1.wrapping_offset(0);
                    *fresh47 |= prev_1 >> 28;
                    let fresh48 = &mut *mbr_1.wrapping_offset(0);
                    *fresh48 |= *sig_2.wrapping_offset(0) << 4;
                    let fresh49 = &mut *mbr_1.wrapping_offset(0);
                    *fresh49 |= *sig_2.wrapping_offset(0) >> 4;
                    let fresh50 = &mut *mbr_1.wrapping_offset(0);
                    *fresh50 |= *sig_2.wrapping_offset(1) << 28;
                    prev_1 = *sig_2.wrapping_offset(0);
                    let t_10: u32 = *mbr_1.wrapping_offset(0);
                    let mut z_0: u32 = *mbr_1.wrapping_offset(0);
                    z_0 |= (t_10 & 0x77777777) << 1;
                    z_0 |= (t_10 & 0xeeeeeeee) >> 1;
                    *mbr_1.wrapping_offset(0) = z_0 & !*sig_2.wrapping_offset(0);
                    i_5 += 8;
                    mbr_1 = mbr_1.wrapping_offset(1);
                    sig_2 = sig_2.wrapping_offset(1);
                }
            }
            let mut st: i32 = height;
            st -= if height > 6 {
                ((height + 1) & 3) + 3
            } else {
                height
            };
            let mut y_0: i32 = st;
            while y_0 < height {
                let mut pattern: u32 = 0xffffffff;
                if height - y_0 == 3 {
                    pattern = 0x77777777_u32;
                } else if height - y_0 == 2 {
                    pattern = 0x33333333_u32;
                } else if height - y_0 == 1 {
                    pattern = 0x11111111_u32;
                }
                if height - y_0 > 4 {
                    let mut prev_2: u32 = 0;
                    let mut cur_sig_2: *mut u32 = if y_0 & 0x4 != 0 { sigma2 } else { sigma1 };
                    let mut cur_mbr_0: *mut u32 = if y_0 & 0x4 != 0 { mbr2 } else { mbr1 };
                    let mut nxt_sig_0: *mut u32 = if y_0 & 0x4 != 0 { sigma1 } else { sigma2 };
                    let mut i_7: i32 = 0_i32;
                    while i_7 < width {
                        let mut t_11: u32 = *nxt_sig_0.wrapping_offset(0);
                        t_11 |= prev_2 >> 28;
                        t_11 |= *nxt_sig_0.wrapping_offset(0) << 4;
                        t_11 |= *nxt_sig_0.wrapping_offset(0) >> 4;
                        t_11 |= *nxt_sig_0.wrapping_offset(1) << 28;
                        prev_2 = *nxt_sig_0.wrapping_offset(0);
                        if !stripe_causal {
                            let fresh51 = &mut *cur_mbr_0.wrapping_offset(0);
                            *fresh51 |= (t_11 & 0x11111111) << 3;
                        }
                        let fresh52 = &mut *cur_mbr_0.wrapping_offset(0);
                        *fresh52 &= !*cur_sig_2.wrapping_offset(0);
                        i_7 += 8;
                        cur_mbr_0 = cur_mbr_0.wrapping_offset(1);
                        cur_sig_2 = cur_sig_2.wrapping_offset(1);
                        nxt_sig_0 = nxt_sig_0.wrapping_offset(1);
                    }
                }
                let mut cur_sig_2: *mut u32 = if y_0 & 0x4 != 0 { sigma2 } else { sigma1 };
                let mut cur_mbr_0: *mut u32 = if y_0 & 0x4 != 0 { mbr2 } else { mbr1 };
                let mut nxt_sig_0: *mut u32 = if y_0 & 0x4 != 0 { sigma1 } else { sigma2 };
                let mut nxt_mbr_0: *mut u32 = if y_0 & 0x4 != 0 { mbr1 } else { mbr2 };
                let val_16: u32 = ((3) << p.wrapping_sub(2)) as u32;
                let mut i_6: i32 = 0_i32;
                while i_6 < width {
                    let mut mbr_2: u32 = *cur_mbr_0 & pattern;
                    let mut new_sig_0: u32 = 0;
                    if mbr_2 != 0 {
                        let mut n_0: i32 = 0_i32;
                        while n_0 < 8 {
                            let mut cwd_2: u32 = sigprop.fetch();
                            let mut cnt_0: u32 = 0;
                            let mut dp_3: *mut u32 =
                                decoded_data.wrapping_offset((y_0 * stride) as isize);
                            dp_3 = dp_3.wrapping_offset((i_6 + n_0) as isize);
                            let mut col_mask_3: u32 = ((0xf) << (4 * n_0)) as u32;
                            let inv_sig_0: u32 = !*cur_sig_2.wrapping_offset(0) & pattern;
                            let end_0: i32 = if n_0 + 4 + i_6 < width {
                                n_0 + 4
                            } else {
                                width - i_6
                            };
                            let mut j_3: i32 = n_0;
                            while j_3 < end_0 {
                                if col_mask_3 & mbr_2 != 0 {
                                    let mut sample_mask_3: u32 = 0x11111111 & col_mask_3;
                                    if mbr_2 & sample_mask_3 != 0 {
                                        if cwd_2 & 1 != 0 {
                                            new_sig_0 |= sample_mask_3;
                                            let t_12: u32 = ((0x32) << (j_3 * 4)) as u32;
                                            mbr_2 |= t_12 & inv_sig_0;
                                        }
                                        cwd_2 >>= 1;
                                        cnt_0 = cnt_0.wrapping_add(1);
                                    }
                                    sample_mask_3 = sample_mask_3.wrapping_add(sample_mask_3);
                                    if mbr_2 & sample_mask_3 != 0 {
                                        if cwd_2 & 1 != 0 {
                                            new_sig_0 |= sample_mask_3;
                                            let t_13: u32 = ((0x74) << (j_3 * 4)) as u32;
                                            mbr_2 |= t_13 & inv_sig_0;
                                        }
                                        cwd_2 >>= 1;
                                        cnt_0 = cnt_0.wrapping_add(1);
                                    }
                                    sample_mask_3 = sample_mask_3.wrapping_add(sample_mask_3);
                                    if mbr_2 & sample_mask_3 != 0 {
                                        if cwd_2 & 1 != 0 {
                                            new_sig_0 |= sample_mask_3;
                                            let t_14: u32 = ((0xe8) << (j_3 * 4)) as u32;
                                            mbr_2 |= t_14 & inv_sig_0;
                                        }
                                        cwd_2 >>= 1;
                                        cnt_0 = cnt_0.wrapping_add(1);
                                    }
                                    sample_mask_3 = sample_mask_3.wrapping_add(sample_mask_3);
                                    if mbr_2 & sample_mask_3 != 0 {
                                        if cwd_2 & 1 != 0 {
                                            new_sig_0 |= sample_mask_3;
                                            let t_15: u32 = ((0xc0) << (j_3 * 4)) as u32;
                                            mbr_2 |= t_15 & inv_sig_0;
                                        }
                                        cwd_2 >>= 1;
                                        cnt_0 = cnt_0.wrapping_add(1);
                                    }
                                }
                                j_3 += 1;
                                dp_3 = dp_3.wrapping_offset(1);
                                col_mask_3 <<= 4;
                            }
                            if new_sig_0 & (0xffff) << (4 * n_0) != 0 {
                                let mut dp_4: *mut u32 =
                                    decoded_data.wrapping_offset((y_0 * stride) as isize);
                                dp_4 = dp_4.wrapping_offset((i_6 + n_0) as isize);
                                let mut col_mask_4: u32 = ((0xf) << (4 * n_0)) as u32;
                                let mut j_4: i32 = n_0;
                                while j_4 < end_0 {
                                    if col_mask_4 & new_sig_0 != 0 {
                                        let mut sample_mask_4: u32 = 0x11111111 & col_mask_4;
                                        if new_sig_0 & sample_mask_4 != 0 {
                                            let fresh53 = &mut *dp_4.wrapping_offset(0);
                                            *fresh53 |= (cwd_2 & 1) << 31 | val_16;
                                            cwd_2 >>= 1;
                                            cnt_0 = cnt_0.wrapping_add(1);
                                        }
                                        sample_mask_4 = sample_mask_4.wrapping_add(sample_mask_4);
                                        if new_sig_0 & sample_mask_4 != 0 {
                                            let fresh54 =
                                                &mut *dp_4.wrapping_offset(stride as isize);
                                            *fresh54 |= (cwd_2 & 1) << 31 | val_16;
                                            cwd_2 >>= 1;
                                            cnt_0 = cnt_0.wrapping_add(1);
                                        }
                                        sample_mask_4 = sample_mask_4.wrapping_add(sample_mask_4);
                                        if new_sig_0 & sample_mask_4 != 0 {
                                            let fresh55 =
                                                &mut *dp_4.wrapping_offset((2 * stride) as isize);
                                            *fresh55 |= (cwd_2 & 1) << 31 | val_16;
                                            cwd_2 >>= 1;
                                            cnt_0 = cnt_0.wrapping_add(1);
                                        }
                                        sample_mask_4 = sample_mask_4.wrapping_add(sample_mask_4);
                                        if new_sig_0 & sample_mask_4 != 0 {
                                            let fresh56 =
                                                &mut *dp_4.wrapping_offset((3 * stride) as isize);
                                            *fresh56 |= (cwd_2 & 1) << 31 | val_16;
                                            cwd_2 >>= 1;
                                            cnt_0 = cnt_0.wrapping_add(1);
                                        }
                                    }
                                    j_4 += 1;
                                    dp_4 = dp_4.wrapping_offset(1);
                                    col_mask_4 <<= 4;
                                }
                            }
                            sigprop.advance(cnt_0);
                            if n_0 == 4 {
                                let mut t_16: u32 = new_sig_0 >> 28;
                                t_16 = t_16 | ((t_16 & 0xe) >> 1 | (t_16 & 7) << 1);
                                let fresh57 = &mut *cur_mbr_0.wrapping_offset(1);
                                *fresh57 |= t_16 & !*cur_sig_2.wrapping_offset(1);
                            }
                            n_0 += 4;
                        }
                    }
                    new_sig_0 |= *cur_sig_2.wrapping_offset(0);
                    let ux_0: u32 = (new_sig_0 & 0x88888888) >> 3;
                    let tx_0: u32 = ux_0 | ux_0 << 4 | ux_0 >> 4;
                    if i_6 > 0 {
                        let fresh58 = &mut *nxt_mbr_0.wrapping_offset(-1_isize);
                        *fresh58 |= ux_0 << 28 & !*nxt_sig_0.wrapping_offset(-1_isize);
                    }
                    let fresh59 = &mut *nxt_mbr_0.wrapping_offset(0);
                    *fresh59 |= tx_0 & !*nxt_sig_0.wrapping_offset(0);
                    let fresh60 = &mut *nxt_mbr_0.wrapping_offset(1);
                    *fresh60 |= ux_0 >> 28 & !*nxt_sig_0.wrapping_offset(1);
                    i_6 += 8;
                    cur_sig_2 = cur_sig_2.wrapping_offset(1);
                    cur_mbr_0 = cur_mbr_0.wrapping_offset(1);
                    nxt_sig_0 = nxt_sig_0.wrapping_offset(1);
                    nxt_mbr_0 = nxt_mbr_0.wrapping_offset(1);
                }
                y_0 += 4;
            }
        }
        let mut y_1: i32 = 0_i32;
        while y_1 < height {
            let mut sp_0: *mut i32 =
                (decoded_data as *mut i32).wrapping_offset((y_1 * stride) as isize);
            let mut x_1: i32 = 0_i32;
            while x_1 < width {
                let val_17: i32 = *sp_0 & 0x7fffffff;
                *sp_0 = if *sp_0 as u32 & 0x80000000 != 0 {
                    -val_17
                } else {
                    val_17
                };
                x_1 += 1;
                sp_0 = sp_0.wrapping_offset(1);
            }
            y_1 += 1;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference implementation of one MagSgn cleanup sample, transcribed
    /// verbatim from the pre-refactor inline blocks (per-`k` literal constants),
    /// so a mistake in `decode_mag_sample`'s `k`-parameterized formulas is caught.
    fn ref_mag(ms_val: u32, u_q: u32, qinf: u32, k: u32, p: u32) -> (u32, u32) {
        let (signbit_shift, sign_mask, sign_shift): (u32, u32, u32) = match k {
            0 => (12, 0x100, 8),
            1 => (13, 0x200, 9),
            2 => (14, 0x400, 10),
            3 => (15, 0x800, 11),
            _ => unreachable!(),
        };
        let m_n = u_q.wrapping_sub(qinf >> signbit_shift & 1);
        let val = ms_val << 31;
        let mut v_n = ms_val & ((1u32 << m_n).wrapping_sub(1));
        v_n |= ((qinf & sign_mask) >> sign_shift) << m_n;
        v_n |= 1;
        (val | v_n.wrapping_add(2) << p.wrapping_sub(1), v_n)
    }

    #[test]
    fn decode_mag_sample_matches_reference() {
        // Distinct byte buffers so the MagSgn fetch yields varied `ms_val`s.
        let buffers: [&[u8]; 4] = [
            &[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0],
            &[0xff, 0x00, 0xaa, 0x55, 0x01, 0x80, 0x7f, 0x3c],
            &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
            &[0xa5, 0x5a, 0xc3, 0x3c, 0xff, 0xfe, 0x10, 0x20],
        ];
        for buf in buffers {
            for k in 0u32..4 {
                // u_q >= 1 keeps m_n in [0, 30] as in real HT codeblocks.
                for &u_q in &[1u32, 2, 5, 10, 20, 30] {
                    for &qinf in &[
                        0x0000u32, 0xffff, 0x1000, 0x2000, 0x4000, 0x8000, 0x0f00, 0x5a5a,
                    ] {
                        for &p in &[1u32, 8, 16, 30] {
                            // Learn ms_val via an independent fetch on a fresh cursor.
                            let mut probe = frwd_struct {
                                data: &[],
                                pos: 0,
                                tmp: 0,
                                bits: 0,
                                unstuff: 0,
                                size: 0,
                                x: 0,
                            };
                            let b1 = buf.to_vec();
                            probe.init(&b1, 0);
                            let ms_val = probe.fetch();
                            let expected = ref_mag(ms_val, u_q, qinf, k, p);

                            let mut msp = frwd_struct {
                                data: &[],
                                pos: 0,
                                tmp: 0,
                                bits: 0,
                                unstuff: 0,
                                size: 0,
                                x: 0,
                            };
                            let b2 = buf.to_vec();
                            msp.init(&b2, 0);
                            let got = msp.decode_mag_sample(u_q, qinf, k, p);
                            assert_eq!(
                                got, expected,
                                "k={k} u_q={u_q} qinf={qinf:#x} p={p} ms_val={ms_val:#x}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn read_le_uint32_is_little_endian() {
        assert_eq!(read_le_uint32(&[0x78, 0x56, 0x34, 0x12]), 0x1234_5678);
        assert_eq!(read_le_uint32(&[0xff, 0xff, 0xff, 0xff]), 0xffff_ffff);
        assert_eq!(read_le_uint32(&[0, 0, 0, 0, 0xaa]), 0);
    }

    #[test]
    fn uvlc_mode_zero_is_unit() {
        // Mode 0 signals both u values are 1 and consumes no bits.
        assert_eq!(decode_init_uvlc(0xffff_ffff, 0), (0, [1, 1]));
        assert_eq!(decode_noninit_uvlc(0xffff_ffff, 0), (0, [1, 1]));
    }
}

/// Robustness tests: feed random / malformed code-block data and headers
/// through the HT block decoder; it must never panic (debug overflow checks
/// included) and never touch memory outside its buffers.
#[cfg(test)]
mod robustness_tests {
    use super::*;
    use crate::event::NoopEventReporter;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as u32
        }
        fn below(&mut self, n: u32) -> u32 {
            self.next() % n
        }
    }

    /// Builds a code-block over `data` with the given segment table and runs
    /// the HT decoder on it.
    #[allow(clippy::too_many_arguments)]
    fn run(
        t1: &mut t1::T1,
        w: i32,
        h: i32,
        data: &mut [u8],
        chunk_lens: &[u32],
        segs: &[(u32, u32)],
        mb: u32,
        numbps: u32,
        cblksty: u32,
    ) -> bool {
        let mut cblk = tcd::opj_tcd_cblk_dec {
            x0: 0,
            y0: 0,
            x1: i64::from(w),
            y1: i64::from(h),
            mb,
            numbps,
            ..Default::default()
        };
        // One base pointer for all chunks (re-borrowing `data` per chunk would
        // invalidate the earlier chunk pointers).
        let base = data.as_mut_ptr();
        let mut off = 0usize;
        for &len in chunk_lens {
            assert!(off + len as usize <= data.len());
            cblk.chunks_storage.push(tcd::opj_tcd_seg_data_chunk {
                data: base.wrapping_add(off),
                len,
            });
            off += len as usize;
        }
        assert!(off <= data.len());
        cblk.numchunks = chunk_lens.len() as u32;
        cblk.numchunksalloc = cblk.numchunks;
        for &(len, passes) in segs {
            cblk.segs_storage.push(tcd::opj_tcd_seg {
                len,
                numpasses: passes,
                real_num_passes: passes,
                ..Default::default()
            });
        }
        cblk.numsegs = segs.len() as u32;
        cblk.real_num_segs = cblk.numsegs;
        let mut rep = NoopEventReporter;
        let rep = NonNull::from(&mut rep as &mut dyn event::EventReporter);
        opj_t1_ht_decode_cblk(t1, &mut cblk, 0, 0, cblksty, rep, thread::MutexHandle::NONE, false)
    }

    /// Like `run`, but decodes into an exactly `w * h` sized `decoded_data`
    /// (the region-decode path) surrounded by canaries, and checks that no
    /// store lands outside the code-block.
    #[allow(clippy::too_many_arguments)]
    fn run_canary(
        t1: &mut t1::T1,
        w: i32,
        h: i32,
        data: &mut [u8],
        segs: &[(u32, u32)],
        mb: u32,
        numbps: u32,
        cblksty: u32,
    ) -> bool {
        const GUARD: usize = 64;
        const CANARY: i32 = 0x5A5A_5A5A;
        let n = (w * h) as usize;
        let mut buf = vec![CANARY; n + 2 * GUARD];
        buf[GUARD..GUARD + n].fill(0);
        let mut cblk = tcd::opj_tcd_cblk_dec {
            x1: i64::from(w),
            y1: i64::from(h),
            mb,
            numbps,
            ..Default::default()
        };
        cblk.chunks_storage.push(tcd::opj_tcd_seg_data_chunk {
            data: data.as_mut_ptr(),
            len: data.len() as u32,
        });
        cblk.numchunks = 1;
        cblk.numchunksalloc = 1;
        for &(len, passes) in segs {
            cblk.segs_storage.push(tcd::opj_tcd_seg {
                len,
                numpasses: passes,
                real_num_passes: passes,
                ..Default::default()
            });
        }
        cblk.numsegs = segs.len() as u32;
        cblk.real_num_segs = cblk.numsegs;
        cblk.decoded_data = buf.as_mut_ptr().wrapping_add(GUARD);
        let mut rep = NoopEventReporter;
        let rep = NonNull::from(&mut rep as &mut dyn event::EventReporter);
        let ok =
            opj_t1_ht_decode_cblk(t1, &mut cblk, 0, 0, cblksty, rep, thread::MutexHandle::NONE, false);
        assert!(buf[..GUARD].iter().all(|&v| v == CANARY), "store before block {w}x{h}");
        assert!(buf[GUARD + n..].iter().all(|&v| v == CANARY), "store after block {w}x{h}");
        ok
    }

    /// Random cleanup / SigProp / MagRef data for edge geometries: every
    /// store stays inside the `w * h` block (checked with canaries).
    #[test]
    fn random_three_pass_codeblocks_stay_in_bounds() {
        let iters = if cfg!(miri) { 8u32 } else { 6000 };
        let dims: [(i32, i32); 12] = [
            (1, 1),
            (1, 2),
            (2, 1),
            (3, 5),
            (5, 3),
            (1, 1024),
            (1024, 1),
            (4, 1024),
            (1024, 4),
            (9, 6),
            (13, 7),
            (64, 64),
        ];
        let mut rng = Rng(0x0dd5_17e5_c0de_b10c);
        let mut t1 = t1::T1::create(false);
        let mut decoded = 0;
        for iter in 0..iters {
            let (w, h) = dims[(iter as usize) % dims.len()];
            let (w, h) = if cfg!(miri) { (w.min(9), h.min(9)) } else { (w, h) };
            let lcup = 4 + rng.below(if cfg!(miri) { 60 } else { 600 });
            let len2 = 1 + rng.below(if cfg!(miri) { 40 } else { 400 });
            let mut data: Vec<u8> = (0..lcup + len2)
                .map(|_| match rng.below(4) {
                    0 => 0,
                    1 => rng.below(0x80) as u8,
                    _ => rng.next() as u8,
                })
                .collect();
            let scup = 2 + rng.below((lcup - 1).min(4078));
            let l = lcup as usize;
            data[l - 1] = (scup >> 4) as u8;
            data[l - 2] = (data[l - 2] & 0xf0) | (scup & 0xf) as u8;
            let mb = 2 + rng.below(29);
            let numbps = 2 + rng.below(mb - 1);
            let cblksty = if rng.below(2) == 0 { J2K_CCP_CBLKSTY_VSC } else { 0 };
            let segs = [(lcup, 1), (len2, 2)];
            if run_canary(&mut t1, w, h, &mut data, &segs, mb, numbps, cblksty) {
                decoded += 1;
            }
        }
        // Make sure the passes past the cleanup are actually exercised.
        assert!(cfg!(miri) || decoded > iters / 10, "only {decoded} decoded");
    }

    #[test]
    fn random_codeblocks_do_not_panic() {
        // Keep the run short under Miri (`cargo miri test`).
        let (iters, max_len) = if cfg!(miri) {
            (24u32, 96u32)
        } else {
            (3000, 2048)
        };
        let dims: [(i32, i32); 9] = [
            (64, 64),
            (32, 32),
            (1, 1),
            (1, 7),
            (7, 1),
            (1024, 4),
            (4, 1024),
            (13, 11),
            (16, 256),
        ];
        let mut rng = Rng(0x1234_5678_9abc_def0);
        let mut t1 = t1::T1::create(false);
        for iter in 0..iters {
            let (w, h) = dims[(iter as usize) % dims.len()];
            let (w, h) = if cfg!(miri) {
                (w.min(16), h.min(16))
            } else {
                (w, h)
            };
            let total = rng.below(max_len) + 1;
            let mut data: Vec<u8> = (0..total).map(|_| rng.next() as u8).collect();
            // Bias the tail (Scup bytes) towards plausible values sometimes.
            if total >= 2 && rng.below(2) == 0 {
                let scup = 2 + rng.below(total.min(4079) - 1);
                let l = total as usize;
                data[l - 1] = (scup >> 4) as u8;
                data[l - 2] = (data[l - 2] & 0xf0) | (scup & 0xf) as u8;
            }
            let nchunks = 1 + rng.below(3);
            let mut chunk_lens = Vec::new();
            let mut rest = total;
            for i in 0..nchunks {
                let l = if i + 1 == nchunks {
                    rest
                } else {
                    rng.below(rest + 1)
                };
                chunk_lens.push(l);
                rest -= l;
            }
            let l1 = if rng.below(4) == 0 {
                rng.next()
            } else {
                rng.below(total + 1)
            };
            let l2 = if rng.below(4) == 0 {
                rng.next()
            } else {
                rng.below(total + 1)
            };
            let nsegs = rng.below(3) as usize;
            let segs = [(l1, 1 + rng.below(3)), (l2, rng.below(4))];
            let mb = rng.below(33);
            let numbps = match rng.below(4) {
                0 => rng.next(),
                _ => rng.below(mb + 2),
            };
            let cblksty = if rng.below(2) == 0 {
                J2K_CCP_CBLKSTY_VSC
            } else {
                0
            };
            t1.mustuse_cblkdatabuffer = rng.below(2) == 0;
            let _ = run(
                &mut t1,
                w,
                h,
                &mut data,
                &chunk_lens,
                &segs[..nsegs],
                mb,
                numbps,
                cblksty,
            );
        }
    }

    #[test]
    fn bad_geometry_is_rejected() {
        let mut t1 = t1::T1::create(false);
        let mut data = vec![0u8; 16];
        // Too large / negative extents must fail cleanly, not assert.
        for (w, h) in [(2048, 2), (2, 2048), (128, 64), (-4, 4), (4, -4)] {
            assert!(!run(&mut t1, w, h, &mut data, &[16], &[(16, 1)], 5, 5, 0));
        }
        // Zero-sized block decodes to nothing.
        assert!(run(&mut t1, 4, 0, &mut data, &[16], &[(16, 1)], 5, 5, 0));
        // No chunks: zero block, also when the data buffer is mandatory.
        t1.mustuse_cblkdatabuffer = true;
        assert!(run(&mut t1, 4, 4, &mut data, &[], &[], 5, 5, 0));
    }

    /// A malformed MEL segment (0xFF followed by a byte > 0x8F) must be
    /// accepted or rejected independently of the buffer's address alignment.
    #[test]
    fn mel_stuffing_check_does_not_depend_on_alignment() {
        const BLOCK: [u8; 31] = [
            0xf3, 0xff, 0x71, 0xff, 0xe3, 0xb4, 0x76, 0x07, 0xba, 0x8b, 0x3c, 0x2f, 0x23, 0x37,
            0xfe, 0xff, 0x1e, 0x1f, 0x80, 0x04, 0xc0, 0xc0, 0xa0, 0x84, 0x2a, 0x21, 0xb0, 0x00,
            0xc0, 0x6c, 0x01,
        ];
        let mut t1 = t1::T1::create(false);
        let mut results = Vec::new();
        for off in 0..4 {
            let mut store = [0u32; 10];
            // SAFETY: `store` is 40 bytes, `off + 31 <= 34`.
            let bytes =
                unsafe { core::slice::from_raw_parts_mut(store.as_mut_ptr() as *mut u8, 40) };
            let data = &mut bytes[off..off + BLOCK.len()];
            data.copy_from_slice(&BLOCK);
            results.push(run(&mut t1, 64, 52, data, &[31], &[(31, 1)], 9, 4, 0));
        }
        assert!(results.iter().all(|&r| r == results[0]), "{results:?}");
    }

    #[test]
    fn overflowing_segment_lengths_are_rejected() {
        let mut t1 = t1::T1::create(false);
        let mut data = vec![0x55u8; 64];
        data[62] = 0x02;
        data[63] = 0x01;
        // lengths1 + lengths2 wraps around u32.
        assert!(!run(
            &mut t1,
            8,
            8,
            &mut data,
            &[64],
            &[(16, 1), (u32::MAX - 8, 2)],
            10,
            8,
            0
        ));
    }
}
