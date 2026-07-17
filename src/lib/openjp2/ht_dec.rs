use super::*;
use core::mem::size_of;
use core::ptr;

const OPJ_FALSE: OPJ_BOOL = 0;
const OPJ_TRUE: OPJ_BOOL = 1;
const J2K_CCP_CBLKSTY_VSC: u32 = 0x08;
static mut ONLY_CLEANUP_PASS_IS_DECODED: OPJ_BOOL = OPJ_FALSE;

const VLC_TBL0: [u16; 1024] = [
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

const VLC_TBL1: [u16; 1024] = [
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

#[derive(Clone, Copy, Debug, Default)]
pub struct dec_mel {
    /// C type: `OPJ_UINT8 *`
    pub data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT64`
    pub tmp: u64,
    /// C type: `int`
    pub bits: i32,
    /// C type: `int`
    pub size: i32,
    /// C type: `OPJ_BOOL`
    pub unstuff: i32,
    /// C type: `int`
    pub k: i32,
    /// C type: `int`
    pub num_runs: i32,
    /// C type: `OPJ_UINT64`
    pub runs: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct rev_struct {
    /// C type: `OPJ_UINT8 *`
    pub data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT64`
    pub tmp: u64,
    /// C type: `OPJ_UINT32`
    pub bits: u32,
    /// C type: `int`
    pub size: i32,
    /// C type: `OPJ_BOOL`
    pub unstuff: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct frwd_struct {
    /// C type: `OPJ_UINT8 *`
    pub data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT64`
    pub tmp: u64,
    /// C type: `OPJ_UINT32`
    pub bits: u32,
    /// C type: `OPJ_BOOL`
    pub unstuff: i32,
    /// C type: `int`
    pub size: i32,
    /// C type: `OPJ_UINT32`
    pub x: u32,
}

/// Original C function: `population_count` (openjpeg/src/lib/openjp2/ht_dec.c:79).
pub unsafe fn population_count(mut val: u32) -> u32 {
    val = val.wrapping_sub((val >> 1) & 0x55555555);
    val = ((val >> 2) & 0x33333333).wrapping_add(val & 0x33333333);
    val = ((val >> 4).wrapping_add(val)) & 0x0f0f0f0f;
    val = val.wrapping_add(val >> 8);
    val = val.wrapping_add(val >> 16);
    val & 0x0000003f
}

/// Original C function: `count_leading_zeros` (openjpeg/src/lib/openjp2/ht_dec.c:107).
pub unsafe fn count_leading_zeros(mut val: u32) -> u32 {
    val |= val >> 1;
    val |= val >> 2;
    val |= val >> 4;
    val |= val >> 8;
    val |= val >> 16;
    32u32.wrapping_sub(population_count(val))
}

/// Original C function: `read_le_uint32` (openjpeg/src/lib/openjp2/ht_dec.c:131).
pub unsafe fn read_le_uint32(data_in: *const core::ffi::c_void) -> u32 {
    u32::from_le_bytes([
        *(data_in as *const u8),
        *(data_in as *const u8).add(1),
        *(data_in as *const u8).add(2),
        *(data_in as *const u8).add(3),
    ])
}

/// Original C function: `mel_read` (openjpeg/src/lib/openjp2/ht_dec.c:177).
pub unsafe fn mel_read(melp: *mut dec_mel) {
    let mut val = 0xFFFF_FFFFu32;
    let mut bits: i32;
    let mut t: u32;
    let mut unstuff: i32;

    if (*melp).bits > 32 {
        return;
    }

    if (*melp).size > 4 {
        val = read_le_uint32((*melp).data as *const core::ffi::c_void);
        (*melp).data = ((*melp).data as *mut u8).add(4) as *mut core::ffi::c_void;
        (*melp).size -= 4;
    } else if (*melp).size > 0 {
        let mut i = 0;
        while (*melp).size > 1 {
            let v = *((*melp).data as *mut u8) as u32;
            (*melp).data = ((*melp).data as *mut u8).add(1) as *mut core::ffi::c_void;
            let m = !(0xFFu32 << i);
            val = (val & m) | (v << i);
            (*melp).size -= 1;
            i += 8;
        }
        let mut v = *((*melp).data as *mut u8) as u32;
        (*melp).data = ((*melp).data as *mut u8).add(1) as *mut core::ffi::c_void;
        v |= 0xF;
        let m = !(0xFFu32 << i);
        val = (val & m) | (v << i);
        (*melp).size -= 1;
    }

    bits = 32 - (*melp).unstuff;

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
    (*melp).unstuff = (((val >> 24) & 0xFF) == 0xFF) as i32;

    (*melp).tmp |= (t as u64) << (64 - bits - (*melp).bits);
    (*melp).bits += bits;
}

/// Original C function: `mel_decode` (openjpeg/src/lib/openjp2/ht_dec.c:259).
pub unsafe fn mel_decode(melp: *mut dec_mel) {
    const MEL_EXP: [i32; 13] = [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 5];

    if (*melp).bits < 6 {
        mel_read(melp);
    }

    while (*melp).bits >= 6 && (*melp).num_runs < 8 {
        let mut eval = MEL_EXP[(*melp).k as usize];
        let mut run;
        if ((*melp).tmp & (1u64 << 63)) != 0 {
            run = 1 << eval;
            run -= 1;
            (*melp).k = if (*melp).k + 1 < 12 {
                (*melp).k + 1
            } else {
                12
            };
            (*melp).tmp <<= 1;
            (*melp).bits -= 1;
            run <<= 1;
        } else {
            run = ((*melp).tmp >> (63 - eval)) as i32 & ((1 << eval) - 1);
            (*melp).k = if (*melp).k - 1 > 0 { (*melp).k - 1 } else { 0 };
            (*melp).tmp <<= eval + 1;
            (*melp).bits -= eval + 1;
            run = (run << 1) + 1;
        }
        eval = (*melp).num_runs * 7;
        (*melp).runs &= !(0x3Fu64 << eval);
        (*melp).runs |= (run as u64) << eval;
        (*melp).num_runs += 1;
    }
}

/// Original C function: `mel_init` (openjpeg/src/lib/openjp2/ht_dec.c:309).
pub unsafe fn mel_init(melp: *mut dec_mel, bbuf: *mut u8, lcup: i32, scup: i32) -> i32 {
    (*melp).data = bbuf.offset((lcup - scup) as isize) as *mut core::ffi::c_void;
    (*melp).bits = 0;
    (*melp).tmp = 0;
    (*melp).unstuff = 0;
    (*melp).size = scup - 1;
    (*melp).k = 0;
    (*melp).num_runs = 0;
    (*melp).runs = 0;

    let num = 4 - (((*melp).data as isize) & 0x3) as i32;
    for _ in 0..num {
        let d;
        let d_bits;

        if (*melp).unstuff != 0 && *((*melp).data as *mut u8) > 0x8F {
            return 0;
        }
        d = if (*melp).size > 0 {
            *((*melp).data as *mut u8) as u64
        } else {
            0xFF
        };
        let d = if (*melp).size == 1 { d | 0xF } else { d };
        if (*melp).size > 0 {
            (*melp).data = ((*melp).data as *mut u8).add(1) as *mut core::ffi::c_void;
        }
        (*melp).size -= 1;
        d_bits = 8 - (*melp).unstuff;
        (*melp).tmp = ((*melp).tmp << d_bits) | d;
        (*melp).bits += d_bits;
        (*melp).unstuff = ((d & 0xFF) == 0xFF) as i32;
    }
    (*melp).tmp <<= 64 - (*melp).bits;
    1
}

/// Original C function: `mel_get_run` (openjpeg/src/lib/openjp2/ht_dec.c:359).
pub unsafe fn mel_get_run(melp: *mut dec_mel) -> i32 {
    if (*melp).num_runs == 0 {
        mel_decode(melp);
    }

    let t = ((*melp).runs & 0x7F) as i32;
    (*melp).runs >>= 7;
    (*melp).num_runs -= 1;
    t
}

/// Original C function: `rev_read` (openjpeg/src/lib/openjp2/ht_dec.c:407).
pub unsafe fn rev_read(vlcp: *mut rev_struct) {
    let mut val = 0u32;
    let mut tmp;
    let mut bits;
    let mut unstuff;

    if (*vlcp).bits > 32 {
        return;
    }
    if (*vlcp).size > 3 {
        val = read_le_uint32(((*vlcp).data as *mut u8).offset(-3) as *const core::ffi::c_void);
        (*vlcp).data = ((*vlcp).data as *mut u8).offset(-4) as *mut core::ffi::c_void;
        (*vlcp).size -= 4;
    } else if (*vlcp).size > 0 {
        let mut i = 24;
        while (*vlcp).size > 0 {
            let v = *((*vlcp).data as *mut u8) as u32;
            (*vlcp).data = ((*vlcp).data as *mut u8).offset(-1) as *mut core::ffi::c_void;
            val |= v << i;
            (*vlcp).size -= 1;
            i -= 8;
        }
    }

    tmp = val >> 24;
    bits = 8 - (((*vlcp).unstuff != 0 && (((val >> 24) & 0x7F) == 0x7F)) as u32);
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

    (*vlcp).tmp |= (tmp as u64) << (*vlcp).bits;
    (*vlcp).bits += bits;
    (*vlcp).unstuff = unstuff;
}

/// Original C function: `rev_init` (openjpeg/src/lib/openjp2/ht_dec.c:475).
pub unsafe fn rev_init(vlcp: *mut rev_struct, data: *mut u8, lcup: i32, scup: i32) {
    (*vlcp).data = data.offset((lcup - 2) as isize) as *mut core::ffi::c_void;
    (*vlcp).size = scup - 2;

    let d = *((*vlcp).data as *mut u8) as u32;
    (*vlcp).data = ((*vlcp).data as *mut u8).offset(-1) as *mut core::ffi::c_void;
    (*vlcp).tmp = (d >> 4) as u64;
    (*vlcp).bits = 4 - (((*vlcp).tmp & 7) == 7) as u32;
    (*vlcp).unstuff = ((d | 0xF) > 0x8F) as i32;

    let num = 1 + (((*vlcp).data as isize) & 0x3) as i32;
    let tnum = if num < (*vlcp).size {
        num
    } else {
        (*vlcp).size
    };
    for _ in 0..tnum {
        let d = *((*vlcp).data as *mut u8) as u64;
        (*vlcp).data = ((*vlcp).data as *mut u8).offset(-1) as *mut core::ffi::c_void;
        let d_bits = 8 - (((*vlcp).unstuff != 0 && ((d & 0x7F) == 0x7F)) as u32);
        (*vlcp).tmp |= d << (*vlcp).bits;
        (*vlcp).bits += d_bits;
        (*vlcp).unstuff = (d > 0x8F) as i32;
    }
    (*vlcp).size -= tnum;
    rev_read(vlcp);
}

/// Original C function: `rev_fetch` (openjpeg/src/lib/openjp2/ht_dec.c:520).
pub unsafe fn rev_fetch(vlcp: *mut rev_struct) -> u32 {
    if (*vlcp).bits < 32 {
        rev_read(vlcp);
        if (*vlcp).bits < 32 {
            rev_read(vlcp);
        }
    }
    (*vlcp).tmp as u32
}

/// Original C function: `rev_advance` (openjpeg/src/lib/openjp2/ht_dec.c:538).
pub unsafe fn rev_advance(vlcp: *mut rev_struct, num_bits: u32) -> u32 {
    assert!(num_bits <= (*vlcp).bits);
    (*vlcp).tmp >>= num_bits;
    (*vlcp).bits -= num_bits;
    (*vlcp).tmp as u32
}

/// Original C function: `rev_read_mrp` (openjpeg/src/lib/openjp2/ht_dec.c:558).
pub unsafe fn rev_read_mrp(mrp: *mut rev_struct) {
    let mut val = 0u32;
    let mut tmp;
    let mut bits;
    let mut unstuff;

    if (*mrp).bits > 32 {
        return;
    }
    if (*mrp).size > 3 {
        val = read_le_uint32(((*mrp).data as *mut u8).offset(-3) as *const core::ffi::c_void);
        (*mrp).data = ((*mrp).data as *mut u8).offset(-4) as *mut core::ffi::c_void;
        (*mrp).size -= 4;
    } else if (*mrp).size > 0 {
        let mut i = 24;
        while (*mrp).size > 0 {
            let v = *((*mrp).data as *mut u8) as u32;
            (*mrp).data = ((*mrp).data as *mut u8).offset(-1) as *mut core::ffi::c_void;
            val |= v << i;
            (*mrp).size -= 1;
            i -= 8;
        }
    }

    tmp = val >> 24;
    bits = 8 - (((*mrp).unstuff != 0 && (((val >> 24) & 0x7F) == 0x7F)) as u32);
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

    (*mrp).tmp |= (tmp as u64) << (*mrp).bits;
    (*mrp).bits += bits;
    (*mrp).unstuff = unstuff;
}

/// Original C function: `rev_init_mrp` (openjpeg/src/lib/openjp2/ht_dec.c:627).
pub unsafe fn rev_init_mrp(mrp: *mut rev_struct, data: *mut u8, lcup: i32, len2: i32) {
    (*mrp).data = data.offset((lcup + len2 - 1) as isize) as *mut core::ffi::c_void;
    (*mrp).size = len2;
    (*mrp).unstuff = 1;
    (*mrp).bits = 0;
    (*mrp).tmp = 0;

    let num = 1 + (((*mrp).data as isize) & 0x3) as i32;
    for _ in 0..num {
        let d = if (*mrp).size > 0 {
            let d = *((*mrp).data as *mut u8) as u64;
            (*mrp).data = ((*mrp).data as *mut u8).offset(-1) as *mut core::ffi::c_void;
            d
        } else {
            0
        };
        (*mrp).size -= 1;
        let d_bits = 8 - (((*mrp).unstuff != 0 && ((d & 0x7F) == 0x7F)) as u32);
        (*mrp).tmp |= d << (*mrp).bits;
        (*mrp).bits += d_bits;
        (*mrp).unstuff = (d > 0x8F) as i32;
    }
    rev_read_mrp(mrp);
}

/// Original C function: `rev_fetch_mrp` (openjpeg/src/lib/openjp2/ht_dec.c:665).
pub unsafe fn rev_fetch_mrp(mrp: *mut rev_struct) -> u32 {
    if (*mrp).bits < 32 {
        rev_read_mrp(mrp);
        if (*mrp).bits < 32 {
            rev_read_mrp(mrp);
        }
    }
    (*mrp).tmp as u32
}

/// Original C function: `rev_advance_mrp` (openjpeg/src/lib/openjp2/ht_dec.c:683).
pub unsafe fn rev_advance_mrp(mrp: *mut rev_struct, num_bits: u32) -> u32 {
    assert!(num_bits <= (*mrp).bits);
    (*mrp).tmp >>= num_bits;
    (*mrp).bits -= num_bits;
    (*mrp).tmp as u32
}

/// Original C function: `decode_init_uvlc` (openjpeg/src/lib/openjp2/ht_dec.c:703).
pub unsafe fn decode_init_uvlc(mut vlc: u32, mode: u32, u: *mut u32) -> u32 {
    const DEC: [u8; 8] = [
        3 | (5 << 2) | (5 << 5),
        1 | (0 << 2) | (1 << 5),
        2 | (0 << 2) | (2 << 5),
        1 | (0 << 2) | (1 << 5),
        3 | (1 << 2) | (3 << 5),
        1 | (0 << 2) | (1 << 5),
        2 | (0 << 2) | (2 << 5),
        1 | (0 << 2) | (1 << 5),
    ];

    let mut consumed_bits = 0;
    if mode == 0 {
        *u.add(0) = 1;
        *u.add(1) = 1;
    } else if mode <= 2 {
        let mut d = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d & 0x3;
        consumed_bits += d & 0x3;

        let suffix_len = (d >> 2) & 0x7;
        consumed_bits += suffix_len;

        d = (d >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        *u.add(0) = if mode == 1 { d + 1 } else { 1 };
        *u.add(1) = if mode == 1 { 1 } else { d + 1 };
    } else if mode == 3 {
        let mut d1 = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d1 & 0x3;
        consumed_bits += d1 & 0x3;

        if (d1 & 0x3) > 2 {
            *u.add(1) = (vlc & 1) + 1 + 1;
            consumed_bits += 1;
            vlc >>= 1;

            let suffix_len = (d1 >> 2) & 0x7;
            consumed_bits += suffix_len;
            d1 = (d1 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
            *u.add(0) = d1 + 1;
        } else {
            let mut d2 = DEC[(vlc & 0x7) as usize] as u32;
            vlc >>= d2 & 0x3;
            consumed_bits += d2 & 0x3;

            let suffix_len = (d1 >> 2) & 0x7;
            consumed_bits += suffix_len;

            d1 = (d1 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
            *u.add(0) = d1 + 1;
            vlc >>= suffix_len;

            let suffix_len = (d2 >> 2) & 0x7;
            consumed_bits += suffix_len;

            d2 = (d2 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
            *u.add(1) = d2 + 1;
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
        *u.add(0) = d1 + 3;
        vlc >>= suffix_len;

        let suffix_len = (d2 >> 2) & 0x7;
        consumed_bits += suffix_len;

        d2 = (d2 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        *u.add(1) = d2 + 3;
    }
    consumed_bits
}

/// Original C function: `decode_noninit_uvlc` (openjpeg/src/lib/openjp2/ht_dec.c:816).
pub unsafe fn decode_noninit_uvlc(mut vlc: u32, mode: u32, u: *mut u32) -> u32 {
    const DEC: [u8; 8] = [
        3 | (5 << 2) | (5 << 5),
        1 | (0 << 2) | (1 << 5),
        2 | (0 << 2) | (2 << 5),
        1 | (0 << 2) | (1 << 5),
        3 | (1 << 2) | (3 << 5),
        1 | (0 << 2) | (1 << 5),
        2 | (0 << 2) | (2 << 5),
        1 | (0 << 2) | (1 << 5),
    ];

    let mut consumed_bits = 0;
    if mode == 0 {
        *u.add(0) = 1;
        *u.add(1) = 1;
    } else if mode <= 2 {
        let mut d = DEC[(vlc & 0x7) as usize] as u32;
        vlc >>= d & 0x3;
        consumed_bits += d & 0x3;

        let suffix_len = (d >> 2) & 0x7;
        consumed_bits += suffix_len;

        d = (d >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        *u.add(0) = if mode == 1 { d + 1 } else { 1 };
        *u.add(1) = if mode == 1 { 1 } else { d + 1 };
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
        *u.add(0) = d1 + 1;
        vlc >>= suffix_len;

        let suffix_len = (d2 >> 2) & 0x7;
        consumed_bits += suffix_len;

        d2 = (d2 >> 5) + (vlc & ((1u32 << suffix_len) - 1));
        *u.add(1) = d2 + 1;
    }
    consumed_bits
}

/// Original C function: `frwd_read` (openjpeg/src/lib/openjp2/ht_dec.c:912).
pub unsafe fn frwd_read(msp: *mut frwd_struct) {
    assert!((*msp).bits <= 32);

    let mut val;
    if (*msp).size > 3 {
        val = read_le_uint32((*msp).data as *const core::ffi::c_void);
        (*msp).data = ((*msp).data as *mut u8).add(4) as *mut core::ffi::c_void;
        (*msp).size -= 4;
    } else if (*msp).size > 0 {
        let mut i = 0;
        val = if (*msp).x != 0 { 0xFFFF_FFFF } else { 0 };
        while (*msp).size > 0 {
            let v = *((*msp).data as *mut u8) as u32;
            (*msp).data = ((*msp).data as *mut u8).add(1) as *mut core::ffi::c_void;
            let m = !(0xFFu32 << i);
            val = (val & m) | (v << i);
            (*msp).size -= 1;
            i += 8;
        }
    } else {
        val = if (*msp).x != 0 { 0xFFFF_FFFF } else { 0 };
    }

    let mut bits = 8 - ((*msp).unstuff != 0) as u32;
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
    (*msp).unstuff = (((val >> 24) & 0xFF) == 0xFF) as i32;

    (*msp).tmp |= (t as u64) << (*msp).bits;
    (*msp).bits += bits;
}

/// Original C function: `frwd_init` (openjpeg/src/lib/openjp2/ht_dec.c:971).
pub unsafe fn frwd_init(msp: *mut frwd_struct, data: *mut u8, size: i32, x: u32) {
    (*msp).data = data as *mut core::ffi::c_void;
    (*msp).tmp = 0;
    (*msp).bits = 0;
    (*msp).unstuff = 0;
    (*msp).size = size;
    (*msp).x = x;
    assert!((*msp).x == 0 || (*msp).x == 0xFF);

    let num = 4 - (((*msp).data as isize) & 0x3) as i32;
    for _ in 0..num {
        let d = if (*msp).size > 0 {
            let d = *((*msp).data as *mut u8) as u64;
            (*msp).data = ((*msp).data as *mut u8).add(1) as *mut core::ffi::c_void;
            d
        } else {
            (*msp).x as u64
        };
        (*msp).size -= 1;
        (*msp).tmp |= d << (*msp).bits;
        (*msp).bits += 8 - ((*msp).unstuff != 0) as u32;
        (*msp).unstuff = ((d & 0xFF) == 0xFF) as i32;
    }
    frwd_read(msp);
}

/// Original C function: `frwd_advance` (openjpeg/src/lib/openjp2/ht_dec.c:1007).
pub unsafe fn frwd_advance(msp: *mut frwd_struct, num_bits: u32) {
    assert!(num_bits <= (*msp).bits);
    (*msp).tmp >>= num_bits;
    (*msp).bits -= num_bits;
}

/// Original C function: `frwd_fetch` (openjpeg/src/lib/openjp2/ht_dec.c:1020).
pub unsafe fn frwd_fetch(msp: *mut frwd_struct) -> u32 {
    if (*msp).bits < 32 {
        frwd_read(msp);
        if (*msp).bits < 32 {
            frwd_read(msp);
        }
    }
    (*msp).tmp as u32
}

/// Original C function: `opj_t1_allocate_buffers` (openjpeg/src/lib/openjp2/ht_dec.c:1039).
pub unsafe fn opj_t1_allocate_buffers(t1: *mut t1::opj_t1, w: u32, h: u32) -> i32 {
    assert!(w <= 1024);
    assert!(h <= 1024);
    assert!(w * h <= 4096);

    let datasize = w * h;
    if datasize > (*t1).datasize {
        opj_malloc::opj_aligned_free((*t1).data as OpjStubField);
        (*t1).data = opj_malloc::opj_aligned_malloc(datasize as usize * size_of::<i32>()) as *mut _;
        if (*t1).data.is_null() {
            return 0;
        }
        (*t1).datasize = datasize;
    }
    if !(*t1).data.is_null() {
        core::ptr::write_bytes(
            (*t1).data as *mut u8,
            0,
            datasize as usize * size_of::<i32>(),
        );
    }

    let flagssize = 132u32 * size_of::<u32>() as u32 * 4u32 + 528u32;
    if flagssize > (*t1).flagssize {
        opj_malloc::opj_aligned_free((*t1).flags as OpjStubField);
        (*t1).flags =
            opj_malloc::opj_aligned_malloc(flagssize as usize * size_of::<u32>()) as *mut _;
        if (*t1).flags.is_null() {
            return 0;
        }
    }
    (*t1).flagssize = flagssize;
    core::ptr::write_bytes(
        (*t1).flags as *mut u8,
        0,
        flagssize as usize * size_of::<u32>(),
    );

    (*t1).w = w;
    (*t1).h = h;
    1
}

/// Original C function: `opj_t1_ht_decode_cblk` (openjpeg/src/lib/openjp2/ht_dec.c:1132).
pub unsafe fn opj_t1_ht_decode_cblk(
    t1: OpjStubField,
    cblk: OpjStubField,
    orient: u32,
    roishift: u32,
    cblksty: u32,
    p_manager: OpjStubField,
    p_manager_mutex: OpjStubField,
    check_pterm: i32,
) -> i32 {
    let _ = orient;
    let _ = check_pterm;
    let t1 = t1 as *mut t1::opj_t1;
    let cblk = cblk as *mut tcd::opj_tcd_cblk_dec;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    let mut cblkdata: *mut OPJ_BYTE = ::core::ptr::null_mut::<OPJ_BYTE>();
    let mut coded_data: *mut OPJ_UINT8 = ::core::ptr::null_mut::<OPJ_UINT8>();
    let mut decoded_data: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
    let mut zero_bplanes: OPJ_UINT32 = 0;
    let mut num_passes: OPJ_UINT32 = 0;
    let mut lengths1: OPJ_UINT32 = 0;
    let mut lengths2: OPJ_UINT32 = 0;
    let mut width: OPJ_INT32 = 0;
    let mut height: OPJ_INT32 = 0;
    let mut stride: OPJ_INT32 = 0;
    let mut pflags: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
    let mut sigma1: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
    let mut sigma2: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
    let mut mbr1: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
    let mut mbr2: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
    let mut sip: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
    let mut sip_shift: OPJ_UINT32 = 0;
    let mut p: OPJ_UINT32 = 0;
    let mut zero_bplanes_p1: OPJ_UINT32 = 0;
    let mut lcup: i32 = 0;
    let mut scup: i32 = 0;
    let mut mel: dec_mel = dec_mel {
        data: ::core::ptr::null_mut::<core::ffi::c_void>(),
        tmp: 0,
        bits: 0,
        size: 0,
        unstuff: 0,
        k: 0,
        num_runs: 0,
        runs: 0,
    };
    let mut vlc: rev_struct = rev_struct {
        data: ::core::ptr::null_mut::<core::ffi::c_void>(),
        tmp: 0,
        bits: 0,
        size: 0,
        unstuff: 0,
    };
    let mut magsgn: frwd_struct = frwd_struct {
        data: ::core::ptr::null_mut::<core::ffi::c_void>(),
        tmp: 0,
        bits: 0,
        unstuff: 0,
        size: 0,
        x: 0,
    };
    let mut sigprop: frwd_struct = frwd_struct {
        data: ::core::ptr::null_mut::<core::ffi::c_void>(),
        tmp: 0,
        bits: 0,
        unstuff: 0,
        size: 0,
        x: 0,
    };
    let mut magref: rev_struct = rev_struct {
        data: ::core::ptr::null_mut::<core::ffi::c_void>(),
        tmp: 0,
        bits: 0,
        size: 0,
        unstuff: 0,
    };
    let mut lsp: *mut OPJ_UINT8 = ::core::ptr::null_mut::<OPJ_UINT8>();
    let mut line_state: *mut OPJ_UINT8 = ::core::ptr::null_mut::<OPJ_UINT8>();
    let mut run: i32 = 0;
    let mut vlc_val: OPJ_UINT32 = 0;
    let mut qinf: [OPJ_UINT32; 2] = [0; 2];
    let mut c_q: OPJ_UINT32 = 0;
    let mut sp: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
    let mut x: OPJ_INT32 = 0;
    let mut y: OPJ_INT32 = 0;
    let mut stripe_causal: OPJ_BOOL =
        (cblksty & J2K_CCP_CBLKSTY_VSC as OPJ_UINT32 != 0 as OPJ_UINT32) as i32;
    let mut cblk_len: OPJ_UINT32 = 0 as OPJ_UINT32;
    if roishift != 0 as OPJ_UINT32 {
        if p_manager_mutex != 0 {
            thread::opj_mutex_lock(p_manager_mutex);
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR as OPJ_INT32,
            b"We do not support ROI in decoding HT codeblocks
\0" as *const u8 as *const i8,
        );
        if p_manager_mutex != 0 {
            thread::opj_mutex_unlock(p_manager_mutex);
        }
        return OPJ_FALSE;
    }
    if opj_t1_allocate_buffers(
        t1,
        ((*cblk).x1 - (*cblk).x0) as OPJ_UINT32,
        ((*cblk).y1 - (*cblk).y0) as OPJ_UINT32,
    ) == 0
    {
        return OPJ_FALSE;
    }
    if (*cblk).mb == 0 as OPJ_UINT32 {
        return OPJ_TRUE;
    }
    zero_bplanes = (*cblk)
        .mb
        .wrapping_add(1 as OPJ_UINT32)
        .wrapping_sub((*cblk).numbps);
    cblk_len = 0 as OPJ_UINT32;
    let mut i: OPJ_UINT32 = 0;
    i = 0 as OPJ_UINT32;
    while i < (*cblk).numchunks {
        cblk_len = (cblk_len as u32).wrapping_add((*(*cblk).chunks.offset(i as isize)).len as u32)
            as OPJ_UINT32 as OPJ_UINT32;
        i = i.wrapping_add(1);
    }
    if (*cblk).numchunks > 1 as OPJ_UINT32 || (*t1).mustuse_cblkdatabuffer != 0 {
        let mut i_0: OPJ_UINT32 = 0;
        if cblk_len > (*t1).cblkdatabuffersize {
            cblkdata =
                opj_malloc::opj_realloc((*t1).cblkdatabuffer as OpjStubField, cblk_len as usize)
                    as *mut OPJ_BYTE;
            if cblkdata.is_null() {
                return OPJ_FALSE;
            }
            (*t1).cblkdatabuffer = cblkdata as *mut core::ffi::c_void;
            (*t1).cblkdatabuffersize = cblk_len;
        }
        cblkdata = (*t1).cblkdatabuffer as *mut OPJ_BYTE;
        if cblkdata.is_null() {
            return OPJ_FALSE;
        }
        cblk_len = 0 as OPJ_UINT32;
        i_0 = 0 as OPJ_UINT32;
        while i_0 < (*cblk).numchunks {
            ptr::copy_nonoverlapping(
                (*(*cblk).chunks.offset(i_0 as isize)).data,
                cblkdata.offset(cblk_len as isize),
                (*(*cblk).chunks.offset(i_0 as isize)).len as usize,
            );
            cblk_len = (cblk_len as u32)
                .wrapping_add((*(*cblk).chunks.offset(i_0 as isize)).len as u32)
                as OPJ_UINT32 as OPJ_UINT32;
            i_0 = i_0.wrapping_add(1);
        }
    } else if (*cblk).numchunks == 1 as OPJ_UINT32 {
        cblkdata = (*(*cblk).chunks.offset(0 as i32 as isize)).data;
    } else {
        return OPJ_TRUE;
    }
    coded_data = cblkdata as *mut OPJ_UINT8;
    decoded_data = (*t1).data as *mut OPJ_UINT32;
    num_passes = if (*cblk).numsegs > 0 as OPJ_UINT32 {
        (*(*cblk).segs.offset(0 as i32 as isize)).real_num_passes
    } else {
        0 as OPJ_UINT32
    };
    num_passes = (num_passes as u32).wrapping_add(
        (if (*cblk).numsegs > 1 as OPJ_UINT32 {
            (*(*cblk).segs.offset(1 as i32 as isize)).real_num_passes
        } else {
            0 as OPJ_UINT32
        }) as u32,
    ) as OPJ_UINT32 as OPJ_UINT32;
    lengths1 = if num_passes > 0 as OPJ_UINT32 {
        (*(*cblk).segs.offset(0 as i32 as isize)).len
    } else {
        0 as OPJ_UINT32
    };
    lengths2 = if num_passes > 1 as OPJ_UINT32 {
        (*(*cblk).segs.offset(1 as i32 as isize)).len
    } else {
        0 as OPJ_UINT32
    };
    width = (*cblk).x1 - (*cblk).x0;
    height = (*cblk).y1 - (*cblk).y0;
    stride = width;
    pflags = (*t1).flags as *mut OPJ_UINT32;
    sigma1 = pflags;
    sigma2 = sigma1.offset(132 as i32 as isize);
    mbr1 = sigma2.offset(132 as i32 as isize);
    mbr2 = mbr1.offset(132 as i32 as isize);
    sip = sigma1;
    sip_shift = 0 as OPJ_UINT32;
    if num_passes > 1 as OPJ_UINT32 && lengths2 == 0 as OPJ_UINT32 {
        if p_manager_mutex != 0 {
            thread::opj_mutex_lock(p_manager_mutex);
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING as OPJ_INT32,
            b"A malformed codeblock that has more than one coding pass, but zero length for 2nd and potentially the 3rd pass in an HT codeblock.
\0"
                as *const u8 as *const i8);
        if p_manager_mutex != 0 {
            thread::opj_mutex_unlock(p_manager_mutex);
        }
        num_passes = 1 as OPJ_UINT32;
    }
    if num_passes > 3 as OPJ_UINT32 {
        if p_manager_mutex != 0 {
            thread::opj_mutex_lock(p_manager_mutex);
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR as OPJ_INT32,
            b"We do not support more than 3 coding passes in an HT codeblock; This codeblocks has %d passes.
\0"
                as *const u8 as *const i8);
        if p_manager_mutex != 0 {
            thread::opj_mutex_unlock(p_manager_mutex);
        }
        return OPJ_FALSE;
    }
    if (*cblk).mb > 30 as OPJ_UINT32 {
        if p_manager_mutex != 0 {
            thread::opj_mutex_lock(p_manager_mutex);
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR as OPJ_INT32,
            b"32 bits are not enough to decode this codeblock, since the number of bitplane, %d, is larger than 30.
\0"
                as *const u8 as *const i8);
        if p_manager_mutex != 0 {
            thread::opj_mutex_unlock(p_manager_mutex);
        }
        return OPJ_FALSE;
    }
    if zero_bplanes > (*cblk).mb {
        if p_manager_mutex != 0 {
            thread::opj_mutex_lock(p_manager_mutex);
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR as OPJ_INT32,
            b"Malformed HT codeblock. Decoding this codeblock is stopped. There are %d zero bitplanes in %d bitplanes.
\0"
                as *const u8 as *const i8);
        if p_manager_mutex != 0 {
            thread::opj_mutex_unlock(p_manager_mutex);
        }
        return OPJ_FALSE;
    } else if zero_bplanes == (*cblk).mb && num_passes > 1 as OPJ_UINT32 {
        if ONLY_CLEANUP_PASS_IS_DECODED == OPJ_FALSE {
            if p_manager_mutex != 0 {
                thread::opj_mutex_lock(p_manager_mutex);
            }
            if ONLY_CLEANUP_PASS_IS_DECODED == OPJ_FALSE {
                ONLY_CLEANUP_PASS_IS_DECODED = OPJ_TRUE as OPJ_BOOL;
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING as OPJ_INT32,
                    b"Malformed HT codeblock. When the number of zero planes bitplanes is equal to the number of bitplanes, only the cleanup pass makes sense, but we have %d passes in this codeblock. Therefore, only the cleanup pass will be decoded. This message will not be displayed again.
\0"
                        as *const u8 as *const i8);
            }
            if p_manager_mutex != 0 {
                thread::opj_mutex_unlock(p_manager_mutex);
            }
        }
        num_passes = 1 as OPJ_UINT32;
    }
    p = (*cblk).numbps;
    zero_bplanes_p1 = zero_bplanes.wrapping_add(1 as OPJ_UINT32);
    if lengths1 < 2 as OPJ_UINT32
        || lengths1 > cblk_len
        || lengths1.wrapping_add(lengths2) > cblk_len
    {
        if p_manager_mutex != 0 {
            thread::opj_mutex_lock(p_manager_mutex);
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR as OPJ_INT32,
            b"Malformed HT codeblock. Invalid codeblock length values.
\0" as *const u8 as *const i8,
        );
        if p_manager_mutex != 0 {
            thread::opj_mutex_unlock(p_manager_mutex);
        }
        return OPJ_FALSE;
    }
    lcup = lengths1 as i32;
    scup = ((*coded_data.offset((lcup - 1 as i32) as isize) as i32) << 4 as i32)
        + (*coded_data.offset((lcup - 2 as i32) as isize) as i32 & 0xf as i32);
    if scup < 2 as i32 || scup > lcup || scup > 4079 as i32 {
        if p_manager_mutex != 0 {
            thread::opj_mutex_lock(p_manager_mutex);
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR as OPJ_INT32,
            b"Malformed HT codeblock. One of the following condition is not met: 2 <= Scup <= min(Lcup, 4079)
\0"
                as *const u8 as *const i8);
        if p_manager_mutex != 0 {
            thread::opj_mutex_unlock(p_manager_mutex);
        }
        return OPJ_FALSE;
    }
    if mel_init(&mut mel, coded_data, lcup, scup) == OPJ_FALSE {
        if p_manager_mutex != 0 {
            thread::opj_mutex_lock(p_manager_mutex);
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR as OPJ_INT32,
            b"Malformed HT codeblock. Incorrect MEL segment sequence.
\0" as *const u8 as *const i8,
        );
        if p_manager_mutex != 0 {
            thread::opj_mutex_unlock(p_manager_mutex);
        }
        return OPJ_FALSE;
    }
    rev_init(&mut vlc, coded_data, lcup, scup);
    frwd_init(&mut magsgn, coded_data, lcup - scup, 0xff as OPJ_UINT32);
    if num_passes > 1 as OPJ_UINT32 {
        frwd_init(
            &mut sigprop,
            coded_data.offset(lengths1 as isize),
            lengths2 as i32,
            0 as OPJ_UINT32,
        );
    }
    if num_passes > 2 as OPJ_UINT32 {
        rev_init_mrp(&mut magref, coded_data, lengths1 as i32, lengths2 as i32);
    }
    line_state = mbr2.offset(132 as i32 as isize) as *mut OPJ_UINT8;
    lsp = line_state;
    *lsp.offset(0 as i32 as isize) = 0 as OPJ_UINT8;
    run = mel_get_run(&mut mel);
    qinf[1 as i32 as usize] = 0 as OPJ_UINT32;
    qinf[0 as i32 as usize] = qinf[1 as i32 as usize];
    c_q = 0 as OPJ_UINT32;
    sp = decoded_data;
    x = 0 as i32 as OPJ_INT32;
    while x < width {
        let mut U_q: [OPJ_UINT32; 2] = [0; 2];
        let mut uvlc_mode: OPJ_UINT32 = 0;
        let mut consumed_bits: OPJ_UINT32 = 0;
        let mut m_n: OPJ_UINT32 = 0;
        let mut v_n: OPJ_UINT32 = 0;
        let mut ms_val: OPJ_UINT32 = 0;
        let mut locs: OPJ_UINT32 = 0;
        vlc_val = rev_fetch(&mut vlc);
        qinf[0 as i32 as usize] =
            VLC_TBL0[(c_q << 7 as i32 | vlc_val & 0x7f as OPJ_UINT32) as usize] as OPJ_UINT32;
        if c_q == 0 as OPJ_UINT32 {
            run -= 2 as i32;
            qinf[0 as i32 as usize] = if run == -(1 as i32) {
                qinf[0 as i32 as usize]
            } else {
                0 as OPJ_UINT32
            };
            if run < 0 as i32 {
                run = mel_get_run(&mut mel);
            }
        }
        c_q = (qinf[0 as i32 as usize] & 0x10 as OPJ_UINT32) >> 4 as i32
            | (qinf[0 as i32 as usize] & 0xe0 as OPJ_UINT32) >> 5 as i32;
        vlc_val = rev_advance(&mut vlc, qinf[0 as i32 as usize] & 0x7 as OPJ_UINT32);
        *sip = (*sip as u32
            | (((qinf[0 as i32 as usize] & 0x30 as OPJ_UINT32) >> 4 as i32
                | (qinf[0 as i32 as usize] & 0xc0 as OPJ_UINT32) >> 2 as i32)
                << sip_shift) as u32) as OPJ_UINT32;
        qinf[1 as i32 as usize] = 0 as OPJ_UINT32;
        if (x + 2 as OPJ_INT32) < width {
            qinf[1 as i32 as usize] =
                VLC_TBL0[(c_q << 7 as i32 | vlc_val & 0x7f as OPJ_UINT32) as usize] as OPJ_UINT32;
            if c_q == 0 as OPJ_UINT32 {
                run -= 2 as i32;
                qinf[1 as i32 as usize] = if run == -(1 as i32) {
                    qinf[1 as i32 as usize]
                } else {
                    0 as OPJ_UINT32
                };
                if run < 0 as i32 {
                    run = mel_get_run(&mut mel);
                }
            }
            c_q = (qinf[1 as i32 as usize] & 0x10 as OPJ_UINT32) >> 4 as i32
                | (qinf[1 as i32 as usize] & 0xe0 as OPJ_UINT32) >> 5 as i32;
            vlc_val = rev_advance(&mut vlc, qinf[1 as i32 as usize] & 0x7 as OPJ_UINT32);
        }
        *sip = (*sip as u32
            | ((qinf[1 as i32 as usize] & 0x30 as OPJ_UINT32
                | (qinf[1 as i32 as usize] & 0xc0 as OPJ_UINT32) << 2 as i32)
                << (4 as OPJ_UINT32).wrapping_add(sip_shift)) as u32) as OPJ_UINT32;
        sip = sip.offset(
            (if x & 0x7 as OPJ_INT32 != 0 {
                1 as i32
            } else {
                0 as i32
            }) as isize,
        );
        sip_shift = (sip_shift as u32 ^ 0x10 as u32) as OPJ_UINT32;
        uvlc_mode = (qinf[0 as i32 as usize] & 0x8 as OPJ_UINT32) >> 3 as i32
            | (qinf[1 as i32 as usize] & 0x8 as OPJ_UINT32) >> 2 as i32;
        if uvlc_mode == 3 as OPJ_UINT32 {
            run -= 2 as i32;
            uvlc_mode = (uvlc_mode as u32).wrapping_add(
                (if run == -(1 as i32) {
                    1 as i32
                } else {
                    0 as i32
                }) as u32,
            ) as OPJ_UINT32 as OPJ_UINT32;
            if run < 0 as i32 {
                run = mel_get_run(&mut mel);
            }
        }
        consumed_bits = decode_init_uvlc(vlc_val, uvlc_mode, &mut U_q as *mut OPJ_UINT32);
        if U_q[0 as i32 as usize] > zero_bplanes_p1 || U_q[1 as i32 as usize] > zero_bplanes_p1 {
            if p_manager_mutex != 0 {
                thread::opj_mutex_lock(p_manager_mutex);
            }
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR as OPJ_INT32,
                b"Malformed HT codeblock. Decoding this codeblock is stopped. U_q is larger than zero bitplanes + 1 
\0"
                    as *const u8 as *const i8);
            if p_manager_mutex != 0 {
                thread::opj_mutex_unlock(p_manager_mutex);
            }
            return OPJ_FALSE;
        }
        vlc_val = rev_advance(&mut vlc, consumed_bits);
        locs = 0xff as OPJ_UINT32;
        if x + 4 as OPJ_INT32 > width {
            locs >>= x + 4 as OPJ_INT32 - width << 1 as i32;
        }
        locs = if height > 1 as OPJ_INT32 {
            locs
        } else {
            locs & 0x55 as OPJ_UINT32
        };
        if ((qinf[0 as i32 as usize] & 0xf0 as OPJ_UINT32) >> 4 as i32
            | qinf[1 as i32 as usize] & 0xf0 as OPJ_UINT32)
            & !locs
            != 0
        {
            if p_manager_mutex != 0 {
                thread::opj_mutex_lock(p_manager_mutex);
            }
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR as OPJ_INT32,
                b"Malformed HT codeblock. VLC code produces significant samples outside the codeblock area.
\0"
                    as *const u8 as *const i8);
            if p_manager_mutex != 0 {
                thread::opj_mutex_unlock(p_manager_mutex);
            }
            return OPJ_FALSE;
        }
        if qinf[0 as i32 as usize] & 0x10 as OPJ_UINT32 != 0 {
            let mut val: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[0 as i32 as usize]
                .wrapping_sub(qinf[0 as i32 as usize] >> 12 as i32 & 1 as OPJ_UINT32);
            frwd_advance(&mut magsgn, m_n);
            val = ms_val << 31 as i32;
            v_n = ms_val & ((1 as OPJ_UINT32) << m_n).wrapping_sub(1 as OPJ_UINT32);
            v_n = (v_n as u32
                | (((qinf[0 as i32 as usize] & 0x100 as OPJ_UINT32) >> 8 as i32) << m_n) as u32)
                as OPJ_UINT32;
            v_n = (v_n as u32 | 1 as u32) as OPJ_UINT32;
            *sp.offset(0 as i32 as isize) =
                val | v_n.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
        } else if locs & 0x1 as OPJ_UINT32 != 0 {
            *sp.offset(0 as i32 as isize) = 0 as OPJ_UINT32;
        }
        if qinf[0 as i32 as usize] & 0x20 as OPJ_UINT32 != 0 {
            let mut val_0: OPJ_UINT32 = 0;
            let mut t: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[0 as i32 as usize]
                .wrapping_sub(qinf[0 as i32 as usize] >> 13 as i32 & 1 as OPJ_UINT32);
            frwd_advance(&mut magsgn, m_n);
            val_0 = ms_val << 31 as i32;
            v_n = ms_val & ((1 as OPJ_UINT32) << m_n).wrapping_sub(1 as OPJ_UINT32);
            v_n = (v_n as u32
                | (((qinf[0 as i32 as usize] & 0x200 as OPJ_UINT32) >> 9 as i32) << m_n) as u32)
                as OPJ_UINT32;
            v_n = (v_n as u32 | 1 as u32) as OPJ_UINT32;
            *sp.offset(stride as isize) =
                val_0 | v_n.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
            t = (*lsp.offset(0 as i32 as isize) as i32 & 0x7f as i32) as OPJ_UINT32;
            v_n = (32 as OPJ_UINT32).wrapping_sub(count_leading_zeros(v_n));
            *lsp.offset(0 as i32 as isize) =
                (0x80 as OPJ_UINT32 | (if t > v_n { t } else { v_n })) as OPJ_UINT8;
        } else if locs & 0x2 as OPJ_UINT32 != 0 {
            *sp.offset(stride as isize) = 0 as OPJ_UINT32;
        }
        lsp = lsp.offset(1);
        sp = sp.offset(1);
        if qinf[0 as i32 as usize] & 0x40 as OPJ_UINT32 != 0 {
            let mut val_1: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[0 as i32 as usize]
                .wrapping_sub(qinf[0 as i32 as usize] >> 14 as i32 & 1 as OPJ_UINT32);
            frwd_advance(&mut magsgn, m_n);
            val_1 = ms_val << 31 as i32;
            v_n = ms_val & ((1 as OPJ_UINT32) << m_n).wrapping_sub(1 as OPJ_UINT32);
            v_n = (v_n as u32
                | (((qinf[0 as i32 as usize] & 0x400 as OPJ_UINT32) >> 10 as i32) << m_n) as u32)
                as OPJ_UINT32;
            v_n = (v_n as u32 | 1 as u32) as OPJ_UINT32;
            *sp.offset(0 as i32 as isize) =
                val_1 | v_n.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
        } else if locs & 0x4 as OPJ_UINT32 != 0 {
            *sp.offset(0 as i32 as isize) = 0 as OPJ_UINT32;
        }
        *lsp.offset(0 as i32 as isize) = 0 as OPJ_UINT8;
        if qinf[0 as i32 as usize] & 0x80 as OPJ_UINT32 != 0 {
            let mut val_2: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[0 as i32 as usize]
                .wrapping_sub(qinf[0 as i32 as usize] >> 15 as i32 & 1 as OPJ_UINT32);
            frwd_advance(&mut magsgn, m_n);
            val_2 = ms_val << 31 as i32;
            v_n = ms_val & ((1 as OPJ_UINT32) << m_n).wrapping_sub(1 as OPJ_UINT32);
            v_n = (v_n as u32
                | (((qinf[0 as i32 as usize] & 0x800 as OPJ_UINT32) >> 11 as i32) << m_n) as u32)
                as OPJ_UINT32;
            v_n = (v_n as u32 | 1 as u32) as OPJ_UINT32;
            *sp.offset(stride as isize) =
                val_2 | v_n.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
            *lsp.offset(0 as i32 as isize) = (0x80 as OPJ_UINT32
                | (32 as OPJ_UINT32).wrapping_sub(count_leading_zeros(v_n)))
                as OPJ_UINT8;
        } else if locs & 0x8 as OPJ_UINT32 != 0 {
            *sp.offset(stride as isize) = 0 as OPJ_UINT32;
        }
        sp = sp.offset(1);
        if qinf[1 as i32 as usize] & 0x10 as OPJ_UINT32 != 0 {
            let mut val_3: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[1 as i32 as usize]
                .wrapping_sub(qinf[1 as i32 as usize] >> 12 as i32 & 1 as OPJ_UINT32);
            frwd_advance(&mut magsgn, m_n);
            val_3 = ms_val << 31 as i32;
            v_n = ms_val & ((1 as OPJ_UINT32) << m_n).wrapping_sub(1 as OPJ_UINT32);
            v_n = (v_n as u32
                | (((qinf[1 as i32 as usize] & 0x100 as OPJ_UINT32) >> 8 as i32) << m_n) as u32)
                as OPJ_UINT32;
            v_n = (v_n as u32 | 1 as u32) as OPJ_UINT32;
            *sp.offset(0 as i32 as isize) =
                val_3 | v_n.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
        } else if locs & 0x10 as OPJ_UINT32 != 0 {
            *sp.offset(0 as i32 as isize) = 0 as OPJ_UINT32;
        }
        if qinf[1 as i32 as usize] & 0x20 as OPJ_UINT32 != 0 {
            let mut val_4: OPJ_UINT32 = 0;
            let mut t_0: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[1 as i32 as usize]
                .wrapping_sub(qinf[1 as i32 as usize] >> 13 as i32 & 1 as OPJ_UINT32);
            frwd_advance(&mut magsgn, m_n);
            val_4 = ms_val << 31 as i32;
            v_n = ms_val & ((1 as OPJ_UINT32) << m_n).wrapping_sub(1 as OPJ_UINT32);
            v_n = (v_n as u32
                | (((qinf[1 as i32 as usize] & 0x200 as OPJ_UINT32) >> 9 as i32) << m_n) as u32)
                as OPJ_UINT32;
            v_n = (v_n as u32 | 1 as u32) as OPJ_UINT32;
            *sp.offset(stride as isize) =
                val_4 | v_n.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
            t_0 = (*lsp.offset(0 as i32 as isize) as i32 & 0x7f as i32) as OPJ_UINT32;
            v_n = (32 as OPJ_UINT32).wrapping_sub(count_leading_zeros(v_n));
            *lsp.offset(0 as i32 as isize) =
                (0x80 as OPJ_UINT32 | (if t_0 > v_n { t_0 } else { v_n })) as OPJ_UINT8;
        } else if locs & 0x20 as OPJ_UINT32 != 0 {
            *sp.offset(stride as isize) = 0 as OPJ_UINT32;
        }
        lsp = lsp.offset(1);
        sp = sp.offset(1);
        if qinf[1 as i32 as usize] & 0x40 as OPJ_UINT32 != 0 {
            let mut val_5: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[1 as i32 as usize]
                .wrapping_sub(qinf[1 as i32 as usize] >> 14 as i32 & 1 as OPJ_UINT32);
            frwd_advance(&mut magsgn, m_n);
            val_5 = ms_val << 31 as i32;
            v_n = ms_val & ((1 as OPJ_UINT32) << m_n).wrapping_sub(1 as OPJ_UINT32);
            v_n = (v_n as u32
                | (((qinf[1 as i32 as usize] & 0x400 as OPJ_UINT32) >> 10 as i32) << m_n) as u32)
                as OPJ_UINT32;
            v_n = (v_n as u32 | 1 as u32) as OPJ_UINT32;
            *sp.offset(0 as i32 as isize) =
                val_5 | v_n.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
        } else if locs & 0x40 as OPJ_UINT32 != 0 {
            *sp.offset(0 as i32 as isize) = 0 as OPJ_UINT32;
        }
        *lsp.offset(0 as i32 as isize) = 0 as OPJ_UINT8;
        if qinf[1 as i32 as usize] & 0x80 as OPJ_UINT32 != 0 {
            let mut val_6: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[1 as i32 as usize]
                .wrapping_sub(qinf[1 as i32 as usize] >> 15 as i32 & 1 as OPJ_UINT32);
            frwd_advance(&mut magsgn, m_n);
            val_6 = ms_val << 31 as i32;
            v_n = ms_val & ((1 as OPJ_UINT32) << m_n).wrapping_sub(1 as OPJ_UINT32);
            v_n = (v_n as u32
                | (((qinf[1 as i32 as usize] & 0x800 as OPJ_UINT32) >> 11 as i32) << m_n) as u32)
                as OPJ_UINT32;
            v_n = (v_n as u32 | 1 as u32) as OPJ_UINT32;
            *sp.offset(stride as isize) =
                val_6 | v_n.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
            *lsp.offset(0 as i32 as isize) = (0x80 as OPJ_UINT32
                | (32 as OPJ_UINT32).wrapping_sub(count_leading_zeros(v_n)))
                as OPJ_UINT8;
        } else if locs & 0x80 as OPJ_UINT32 != 0 {
            *sp.offset(stride as isize) = 0 as OPJ_UINT32;
        }
        sp = sp.offset(1);
        x = (x as i32 + 4 as i32) as OPJ_INT32;
    }
    y = 2 as i32 as OPJ_INT32;
    while y < height {
        let mut sip_0: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
        let mut ls0: OPJ_UINT8 = 0;
        let mut x_0: OPJ_INT32 = 0;
        sip_shift = (sip_shift as u32 ^ 0x2 as u32) as OPJ_UINT32;
        sip_shift = (sip_shift as u32 & 0xffffffef as u32) as OPJ_UINT32;
        sip_0 = if y & 0x4 as OPJ_INT32 != 0 {
            sigma2
        } else {
            sigma1
        };
        lsp = line_state;
        ls0 = *lsp.offset(0 as i32 as isize);
        *lsp.offset(0 as i32 as isize) = 0 as OPJ_UINT8;
        sp = decoded_data.offset((y * stride) as isize);
        c_q = 0 as OPJ_UINT32;
        x_0 = 0 as i32 as OPJ_INT32;
        while x_0 < width {
            let mut U_q_0: [OPJ_UINT32; 2] = [0; 2];
            let mut uvlc_mode_0: OPJ_UINT32 = 0;
            let mut consumed_bits_0: OPJ_UINT32 = 0;
            let mut m_n_0: OPJ_UINT32 = 0;
            let mut v_n_0: OPJ_UINT32 = 0;
            let mut ms_val_0: OPJ_UINT32 = 0;
            let mut locs_0: OPJ_UINT32 = 0;
            c_q = (c_q as u32 | (ls0 as i32 >> 7 as i32) as u32) as OPJ_UINT32;
            c_q = (c_q as u32
                | (*lsp.offset(1 as i32 as isize) as i32 >> 5 as i32 & 0x4 as i32) as u32)
                as OPJ_UINT32;
            vlc_val = rev_fetch(&mut vlc);
            qinf[0 as i32 as usize] =
                VLC_TBL1[(c_q << 7 as i32 | vlc_val & 0x7f as OPJ_UINT32) as usize] as OPJ_UINT32;
            if c_q == 0 as OPJ_UINT32 {
                run -= 2 as i32;
                qinf[0 as i32 as usize] = if run == -(1 as i32) {
                    qinf[0 as i32 as usize]
                } else {
                    0 as OPJ_UINT32
                };
                if run < 0 as i32 {
                    run = mel_get_run(&mut mel);
                }
            }
            c_q = (qinf[0 as i32 as usize] & 0x40 as OPJ_UINT32) >> 5 as i32
                | (qinf[0 as i32 as usize] & 0x80 as OPJ_UINT32) >> 6 as i32;
            vlc_val = rev_advance(&mut vlc, qinf[0 as i32 as usize] & 0x7 as OPJ_UINT32);
            *sip_0 = (*sip_0 as u32
                | (((qinf[0 as i32 as usize] & 0x30 as OPJ_UINT32) >> 4 as i32
                    | (qinf[0 as i32 as usize] & 0xc0 as OPJ_UINT32) >> 2 as i32)
                    << sip_shift) as u32) as OPJ_UINT32;
            qinf[1 as i32 as usize] = 0 as OPJ_UINT32;
            if (x_0 + 2 as OPJ_INT32) < width {
                c_q = (c_q as u32 | (*lsp.offset(1 as i32 as isize) as i32 >> 7 as i32) as u32)
                    as OPJ_UINT32;
                c_q = (c_q as u32
                    | (*lsp.offset(2 as i32 as isize) as i32 >> 5 as i32 & 0x4 as i32) as u32)
                    as OPJ_UINT32;
                qinf[1 as i32 as usize] = VLC_TBL1
                    [(c_q << 7 as i32 | vlc_val & 0x7f as OPJ_UINT32) as usize]
                    as OPJ_UINT32;
                if c_q == 0 as OPJ_UINT32 {
                    run -= 2 as i32;
                    qinf[1 as i32 as usize] = if run == -(1 as i32) {
                        qinf[1 as i32 as usize]
                    } else {
                        0 as OPJ_UINT32
                    };
                    if run < 0 as i32 {
                        run = mel_get_run(&mut mel);
                    }
                }
                c_q = (qinf[1 as i32 as usize] & 0x40 as OPJ_UINT32) >> 5 as i32
                    | (qinf[1 as i32 as usize] & 0x80 as OPJ_UINT32) >> 6 as i32;
                vlc_val = rev_advance(&mut vlc, qinf[1 as i32 as usize] & 0x7 as OPJ_UINT32);
            }
            *sip_0 = (*sip_0 as u32
                | ((qinf[1 as i32 as usize] & 0x30 as OPJ_UINT32
                    | (qinf[1 as i32 as usize] & 0xc0 as OPJ_UINT32) << 2 as i32)
                    << (4 as OPJ_UINT32).wrapping_add(sip_shift)) as u32)
                as OPJ_UINT32;
            sip_0 = sip_0.offset(
                (if x_0 & 0x7 as OPJ_INT32 != 0 {
                    1 as i32
                } else {
                    0 as i32
                }) as isize,
            );
            sip_shift = (sip_shift as u32 ^ 0x10 as u32) as OPJ_UINT32;
            uvlc_mode_0 = (qinf[0 as i32 as usize] & 0x8 as OPJ_UINT32) >> 3 as i32
                | (qinf[1 as i32 as usize] & 0x8 as OPJ_UINT32) >> 2 as i32;
            consumed_bits_0 =
                decode_noninit_uvlc(vlc_val, uvlc_mode_0, &mut U_q_0 as *mut OPJ_UINT32);
            vlc_val = rev_advance(&mut vlc, consumed_bits_0);
            if qinf[0 as i32 as usize]
                & 0xf0 as OPJ_UINT32
                & (qinf[0 as i32 as usize] & 0xf0 as OPJ_UINT32).wrapping_sub(1 as OPJ_UINT32)
                != 0
            {
                let mut E: OPJ_UINT32 = ls0 as OPJ_UINT32 & 0x7f as OPJ_UINT32;
                E = if E > *lsp.offset(1 as i32 as isize) as OPJ_UINT32 & 0x7f as OPJ_UINT32 {
                    E
                } else {
                    *lsp.offset(1 as i32 as isize) as OPJ_UINT32 & 0x7f as OPJ_UINT32
                };
                U_q_0[0 as i32 as usize] = (U_q_0[0 as i32 as usize] as u32).wrapping_add(
                    (if E > 2 as OPJ_UINT32 {
                        E.wrapping_sub(2 as OPJ_UINT32)
                    } else {
                        0 as OPJ_UINT32
                    }) as u32,
                ) as OPJ_UINT32 as OPJ_UINT32;
            }
            if qinf[1 as i32 as usize]
                & 0xf0 as OPJ_UINT32
                & (qinf[1 as i32 as usize] & 0xf0 as OPJ_UINT32).wrapping_sub(1 as OPJ_UINT32)
                != 0
            {
                let mut E_0: OPJ_UINT32 =
                    *lsp.offset(1 as i32 as isize) as OPJ_UINT32 & 0x7f as OPJ_UINT32;
                E_0 = if E_0 > *lsp.offset(2 as i32 as isize) as OPJ_UINT32 & 0x7f as OPJ_UINT32 {
                    E_0
                } else {
                    *lsp.offset(2 as i32 as isize) as OPJ_UINT32 & 0x7f as OPJ_UINT32
                };
                U_q_0[1 as i32 as usize] = (U_q_0[1 as i32 as usize] as u32).wrapping_add(
                    (if E_0 > 2 as OPJ_UINT32 {
                        E_0.wrapping_sub(2 as OPJ_UINT32)
                    } else {
                        0 as OPJ_UINT32
                    }) as u32,
                ) as OPJ_UINT32 as OPJ_UINT32;
            }
            if U_q_0[0 as i32 as usize] > zero_bplanes_p1
                || U_q_0[1 as i32 as usize] > zero_bplanes_p1
            {
                if p_manager_mutex != 0 {
                    thread::opj_mutex_lock(p_manager_mutex);
                }
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR as OPJ_INT32,
                    b"Malformed HT codeblock. Decoding this codeblock is stopped. U_q islarger than bitplanes + 1 
\0"
                        as *const u8 as *const i8);
                if p_manager_mutex != 0 {
                    thread::opj_mutex_unlock(p_manager_mutex);
                }
                return OPJ_FALSE;
            }
            ls0 = *lsp.offset(2 as i32 as isize);
            let ref mut fresh14 = *lsp.offset(2 as i32 as isize);
            *fresh14 = 0 as OPJ_UINT8;
            *lsp.offset(1 as i32 as isize) = *fresh14;
            locs_0 = 0xff as OPJ_UINT32;
            if x_0 + 4 as OPJ_INT32 > width {
                locs_0 >>= x_0 + 4 as OPJ_INT32 - width << 1 as i32;
            }
            locs_0 = if y + 2 as OPJ_INT32 <= height {
                locs_0
            } else {
                locs_0 & 0x55 as OPJ_UINT32
            };
            if ((qinf[0 as i32 as usize] & 0xf0 as OPJ_UINT32) >> 4 as i32
                | qinf[1 as i32 as usize] & 0xf0 as OPJ_UINT32)
                & !locs_0
                != 0
            {
                if p_manager_mutex != 0 {
                    thread::opj_mutex_lock(p_manager_mutex);
                }
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR as OPJ_INT32,
                    b"Malformed HT codeblock. VLC code produces significant samples outside the codeblock area.
\0"
                        as *const u8 as *const i8);
                if p_manager_mutex != 0 {
                    thread::opj_mutex_unlock(p_manager_mutex);
                }
                return OPJ_FALSE;
            }
            if qinf[0 as i32 as usize] & 0x10 as OPJ_UINT32 != 0 {
                let mut val_7: OPJ_UINT32 = 0;
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[0 as i32 as usize]
                    .wrapping_sub(qinf[0 as i32 as usize] >> 12 as i32 & 1 as OPJ_UINT32);
                frwd_advance(&mut magsgn, m_n_0);
                val_7 = ms_val_0 << 31 as i32;
                v_n_0 = ms_val_0 & ((1 as OPJ_UINT32) << m_n_0).wrapping_sub(1 as OPJ_UINT32);
                v_n_0 = (v_n_0 as u32
                    | (((qinf[0 as i32 as usize] & 0x100 as OPJ_UINT32) >> 8 as i32) << m_n_0)
                        as u32) as OPJ_UINT32;
                v_n_0 = (v_n_0 as u32 | 1 as u32) as OPJ_UINT32;
                *sp.offset(0 as i32 as isize) =
                    val_7 | v_n_0.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
            } else if locs_0 & 0x1 as OPJ_UINT32 != 0 {
                *sp.offset(0 as i32 as isize) = 0 as OPJ_UINT32;
            }
            if qinf[0 as i32 as usize] & 0x20 as OPJ_UINT32 != 0 {
                let mut val_8: OPJ_UINT32 = 0;
                let mut t_1: OPJ_UINT32 = 0;
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[0 as i32 as usize]
                    .wrapping_sub(qinf[0 as i32 as usize] >> 13 as i32 & 1 as OPJ_UINT32);
                frwd_advance(&mut magsgn, m_n_0);
                val_8 = ms_val_0 << 31 as i32;
                v_n_0 = ms_val_0 & ((1 as OPJ_UINT32) << m_n_0).wrapping_sub(1 as OPJ_UINT32);
                v_n_0 = (v_n_0 as u32
                    | (((qinf[0 as i32 as usize] & 0x200 as OPJ_UINT32) >> 9 as i32) << m_n_0)
                        as u32) as OPJ_UINT32;
                v_n_0 = (v_n_0 as u32 | 1 as u32) as OPJ_UINT32;
                *sp.offset(stride as isize) =
                    val_8 | v_n_0.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
                t_1 = (*lsp.offset(0 as i32 as isize) as i32 & 0x7f as i32) as OPJ_UINT32;
                v_n_0 = (32 as OPJ_UINT32).wrapping_sub(count_leading_zeros(v_n_0));
                *lsp.offset(0 as i32 as isize) =
                    (0x80 as OPJ_UINT32 | (if t_1 > v_n_0 { t_1 } else { v_n_0 })) as OPJ_UINT8;
            } else if locs_0 & 0x2 as OPJ_UINT32 != 0 {
                *sp.offset(stride as isize) = 0 as OPJ_UINT32;
            }
            lsp = lsp.offset(1);
            sp = sp.offset(1);
            if qinf[0 as i32 as usize] & 0x40 as OPJ_UINT32 != 0 {
                let mut val_9: OPJ_UINT32 = 0;
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[0 as i32 as usize]
                    .wrapping_sub(qinf[0 as i32 as usize] >> 14 as i32 & 1 as OPJ_UINT32);
                frwd_advance(&mut magsgn, m_n_0);
                val_9 = ms_val_0 << 31 as i32;
                v_n_0 = ms_val_0 & ((1 as OPJ_UINT32) << m_n_0).wrapping_sub(1 as OPJ_UINT32);
                v_n_0 = (v_n_0 as u32
                    | (((qinf[0 as i32 as usize] & 0x400 as OPJ_UINT32) >> 10 as i32) << m_n_0)
                        as u32) as OPJ_UINT32;
                v_n_0 = (v_n_0 as u32 | 1 as u32) as OPJ_UINT32;
                *sp.offset(0 as i32 as isize) =
                    val_9 | v_n_0.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
            } else if locs_0 & 0x4 as OPJ_UINT32 != 0 {
                *sp.offset(0 as i32 as isize) = 0 as OPJ_UINT32;
            }
            if qinf[0 as i32 as usize] & 0x80 as OPJ_UINT32 != 0 {
                let mut val_10: OPJ_UINT32 = 0;
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[0 as i32 as usize]
                    .wrapping_sub(qinf[0 as i32 as usize] >> 15 as i32 & 1 as OPJ_UINT32);
                frwd_advance(&mut magsgn, m_n_0);
                val_10 = ms_val_0 << 31 as i32;
                v_n_0 = ms_val_0 & ((1 as OPJ_UINT32) << m_n_0).wrapping_sub(1 as OPJ_UINT32);
                v_n_0 = (v_n_0 as u32
                    | (((qinf[0 as i32 as usize] & 0x800 as OPJ_UINT32) >> 11 as i32) << m_n_0)
                        as u32) as OPJ_UINT32;
                v_n_0 = (v_n_0 as u32 | 1 as u32) as OPJ_UINT32;
                *sp.offset(stride as isize) =
                    val_10 | v_n_0.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
                *lsp.offset(0 as i32 as isize) = (0x80 as OPJ_UINT32
                    | (32 as OPJ_UINT32).wrapping_sub(count_leading_zeros(v_n_0)))
                    as OPJ_UINT8;
            } else if locs_0 & 0x8 as OPJ_UINT32 != 0 {
                *sp.offset(stride as isize) = 0 as OPJ_UINT32;
            }
            sp = sp.offset(1);
            if qinf[1 as i32 as usize] & 0x10 as OPJ_UINT32 != 0 {
                let mut val_11: OPJ_UINT32 = 0;
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[1 as i32 as usize]
                    .wrapping_sub(qinf[1 as i32 as usize] >> 12 as i32 & 1 as OPJ_UINT32);
                frwd_advance(&mut magsgn, m_n_0);
                val_11 = ms_val_0 << 31 as i32;
                v_n_0 = ms_val_0 & ((1 as OPJ_UINT32) << m_n_0).wrapping_sub(1 as OPJ_UINT32);
                v_n_0 = (v_n_0 as u32
                    | (((qinf[1 as i32 as usize] & 0x100 as OPJ_UINT32) >> 8 as i32) << m_n_0)
                        as u32) as OPJ_UINT32;
                v_n_0 = (v_n_0 as u32 | 1 as u32) as OPJ_UINT32;
                *sp.offset(0 as i32 as isize) =
                    val_11 | v_n_0.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
            } else if locs_0 & 0x10 as OPJ_UINT32 != 0 {
                *sp.offset(0 as i32 as isize) = 0 as OPJ_UINT32;
            }
            if qinf[1 as i32 as usize] & 0x20 as OPJ_UINT32 != 0 {
                let mut val_12: OPJ_UINT32 = 0;
                let mut t_2: OPJ_UINT32 = 0;
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[1 as i32 as usize]
                    .wrapping_sub(qinf[1 as i32 as usize] >> 13 as i32 & 1 as OPJ_UINT32);
                frwd_advance(&mut magsgn, m_n_0);
                val_12 = ms_val_0 << 31 as i32;
                v_n_0 = ms_val_0 & ((1 as OPJ_UINT32) << m_n_0).wrapping_sub(1 as OPJ_UINT32);
                v_n_0 = (v_n_0 as u32
                    | (((qinf[1 as i32 as usize] & 0x200 as OPJ_UINT32) >> 9 as i32) << m_n_0)
                        as u32) as OPJ_UINT32;
                v_n_0 = (v_n_0 as u32 | 1 as u32) as OPJ_UINT32;
                *sp.offset(stride as isize) =
                    val_12 | v_n_0.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
                t_2 = (*lsp.offset(0 as i32 as isize) as i32 & 0x7f as i32) as OPJ_UINT32;
                v_n_0 = (32 as OPJ_UINT32).wrapping_sub(count_leading_zeros(v_n_0));
                *lsp.offset(0 as i32 as isize) =
                    (0x80 as OPJ_UINT32 | (if t_2 > v_n_0 { t_2 } else { v_n_0 })) as OPJ_UINT8;
            } else if locs_0 & 0x20 as OPJ_UINT32 != 0 {
                *sp.offset(stride as isize) = 0 as OPJ_UINT32;
            }
            lsp = lsp.offset(1);
            sp = sp.offset(1);
            if qinf[1 as i32 as usize] & 0x40 as OPJ_UINT32 != 0 {
                let mut val_13: OPJ_UINT32 = 0;
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[1 as i32 as usize]
                    .wrapping_sub(qinf[1 as i32 as usize] >> 14 as i32 & 1 as OPJ_UINT32);
                frwd_advance(&mut magsgn, m_n_0);
                val_13 = ms_val_0 << 31 as i32;
                v_n_0 = ms_val_0 & ((1 as OPJ_UINT32) << m_n_0).wrapping_sub(1 as OPJ_UINT32);
                v_n_0 = (v_n_0 as u32
                    | (((qinf[1 as i32 as usize] & 0x400 as OPJ_UINT32) >> 10 as i32) << m_n_0)
                        as u32) as OPJ_UINT32;
                v_n_0 = (v_n_0 as u32 | 1 as u32) as OPJ_UINT32;
                *sp.offset(0 as i32 as isize) =
                    val_13 | v_n_0.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
            } else if locs_0 & 0x40 as OPJ_UINT32 != 0 {
                *sp.offset(0 as i32 as isize) = 0 as OPJ_UINT32;
            }
            if qinf[1 as i32 as usize] & 0x80 as OPJ_UINT32 != 0 {
                let mut val_14: OPJ_UINT32 = 0;
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[1 as i32 as usize]
                    .wrapping_sub(qinf[1 as i32 as usize] >> 15 as i32 & 1 as OPJ_UINT32);
                frwd_advance(&mut magsgn, m_n_0);
                val_14 = ms_val_0 << 31 as i32;
                v_n_0 = ms_val_0 & ((1 as OPJ_UINT32) << m_n_0).wrapping_sub(1 as OPJ_UINT32);
                v_n_0 = (v_n_0 as u32
                    | (((qinf[1 as i32 as usize] & 0x800 as OPJ_UINT32) >> 11 as i32) << m_n_0)
                        as u32) as OPJ_UINT32;
                v_n_0 = (v_n_0 as u32 | 1 as u32) as OPJ_UINT32;
                *sp.offset(stride as isize) =
                    val_14 | v_n_0.wrapping_add(2 as OPJ_UINT32) << p.wrapping_sub(1 as OPJ_UINT32);
                *lsp.offset(0 as i32 as isize) = (0x80 as OPJ_UINT32
                    | (32 as OPJ_UINT32).wrapping_sub(count_leading_zeros(v_n_0)))
                    as OPJ_UINT8;
            } else if locs_0 & 0x80 as OPJ_UINT32 != 0 {
                *sp.offset(stride as isize) = 0 as OPJ_UINT32;
            }
            sp = sp.offset(1);
            x_0 = (x_0 as i32 + 4 as i32) as OPJ_INT32;
        }
        y = (y as i32 + 2 as i32) as OPJ_INT32;
        if num_passes > 1 as OPJ_UINT32 && y & 3 as OPJ_INT32 == 0 as OPJ_INT32 {
            if num_passes > 2 as OPJ_UINT32 {
                let mut cur_sig: *mut OPJ_UINT32 = if y & 0x4 as OPJ_INT32 != 0 {
                    sigma1
                } else {
                    sigma2
                };
                let mut dpp: *mut OPJ_UINT32 =
                    decoded_data.offset(((y - 4 as OPJ_INT32) * stride) as isize);
                let mut half: OPJ_UINT32 = (1 as OPJ_UINT32) << p.wrapping_sub(2 as OPJ_UINT32);
                let mut i_1: OPJ_INT32 = 0;
                i_1 = 0 as i32 as OPJ_INT32;
                while i_1 < width {
                    let mut cwd: OPJ_UINT32 = rev_fetch_mrp(&mut magref);
                    let fresh15 = cur_sig;
                    cur_sig = cur_sig.offset(1);
                    let mut sig: OPJ_UINT32 = *fresh15;
                    let mut col_mask: OPJ_UINT32 = 0xf as OPJ_UINT32;
                    let mut dp: *mut OPJ_UINT32 = dpp.offset(i_1 as isize);
                    if sig != 0 {
                        let mut j: i32 = 0;
                        j = 0 as i32;
                        while j < 8 as i32 {
                            if sig & col_mask != 0 {
                                let mut sample_mask: OPJ_UINT32 =
                                    0x11111111 as OPJ_UINT32 & col_mask;
                                if sig & sample_mask != 0 {
                                    let mut sym: OPJ_UINT32 = 0;
                                    assert!(*dp.offset(0 as i32 as isize) != 0 as OPJ_UINT32);
                                    sym = cwd & 1 as OPJ_UINT32;
                                    let ref mut fresh16 = *dp.offset(0 as i32 as isize);
                                    *fresh16 = (*fresh16 as u32
                                        ^ ((1 as OPJ_UINT32).wrapping_sub(sym)
                                            << p.wrapping_sub(1 as OPJ_UINT32))
                                            as u32)
                                        as OPJ_UINT32;
                                    let ref mut fresh17 = *dp.offset(0 as i32 as isize);
                                    *fresh17 = (*fresh17 as u32 | half as u32) as OPJ_UINT32;
                                    cwd >>= 1 as i32;
                                }
                                sample_mask = (sample_mask as u32).wrapping_add(sample_mask as u32)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if sig & sample_mask != 0 {
                                    let mut sym_0: OPJ_UINT32 = 0;
                                    assert!(*dp.offset(stride as isize) != 0 as OPJ_UINT32);
                                    sym_0 = cwd & 1 as OPJ_UINT32;
                                    let ref mut fresh18 = *dp.offset(stride as isize);
                                    *fresh18 = (*fresh18 as u32
                                        ^ ((1 as OPJ_UINT32).wrapping_sub(sym_0)
                                            << p.wrapping_sub(1 as OPJ_UINT32))
                                            as u32)
                                        as OPJ_UINT32;
                                    let ref mut fresh19 = *dp.offset(stride as isize);
                                    *fresh19 = (*fresh19 as u32 | half as u32) as OPJ_UINT32;
                                    cwd >>= 1 as i32;
                                }
                                sample_mask = (sample_mask as u32).wrapping_add(sample_mask as u32)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if sig & sample_mask != 0 {
                                    let mut sym_1: OPJ_UINT32 = 0;
                                    assert!(
                                        *dp.offset((2 as OPJ_INT32 * stride) as isize)
                                            != 0 as OPJ_UINT32
                                    );
                                    sym_1 = cwd & 1 as OPJ_UINT32;
                                    let ref mut fresh20 =
                                        *dp.offset((2 as OPJ_INT32 * stride) as isize);
                                    *fresh20 = (*fresh20 as u32
                                        ^ ((1 as OPJ_UINT32).wrapping_sub(sym_1)
                                            << p.wrapping_sub(1 as OPJ_UINT32))
                                            as u32)
                                        as OPJ_UINT32;
                                    let ref mut fresh21 =
                                        *dp.offset((2 as OPJ_INT32 * stride) as isize);
                                    *fresh21 = (*fresh21 as u32 | half as u32) as OPJ_UINT32;
                                    cwd >>= 1 as i32;
                                }
                                sample_mask = (sample_mask as u32).wrapping_add(sample_mask as u32)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if sig & sample_mask != 0 {
                                    let mut sym_2: OPJ_UINT32 = 0;
                                    assert!(
                                        *dp.offset((3 as OPJ_INT32 * stride) as isize)
                                            != 0 as OPJ_UINT32
                                    );
                                    sym_2 = cwd & 1 as OPJ_UINT32;
                                    let ref mut fresh22 =
                                        *dp.offset((3 as OPJ_INT32 * stride) as isize);
                                    *fresh22 = (*fresh22 as u32
                                        ^ ((1 as OPJ_UINT32).wrapping_sub(sym_2)
                                            << p.wrapping_sub(1 as OPJ_UINT32))
                                            as u32)
                                        as OPJ_UINT32;
                                    let ref mut fresh23 =
                                        *dp.offset((3 as OPJ_INT32 * stride) as isize);
                                    *fresh23 = (*fresh23 as u32 | half as u32) as OPJ_UINT32;
                                    cwd >>= 1 as i32;
                                }
                                sample_mask = (sample_mask as u32).wrapping_add(sample_mask as u32)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                            }
                            col_mask <<= 4 as i32;
                            j += 1;
                            dp = dp.offset(1);
                        }
                    }
                    rev_advance_mrp(&mut magref, population_count(sig));
                    i_1 = (i_1 as i32 + 8 as i32) as OPJ_INT32;
                }
            }
            if y >= 4 as OPJ_INT32 {
                let mut sig_0: *mut OPJ_UINT32 = if y & 0x4 as OPJ_INT32 != 0 {
                    sigma1
                } else {
                    sigma2
                };
                let mut mbr: *mut OPJ_UINT32 = if y & 0x4 as OPJ_INT32 != 0 {
                    mbr1
                } else {
                    mbr2
                };
                let mut prev: OPJ_UINT32 = 0 as OPJ_UINT32;
                let mut i_2: OPJ_INT32 = 0;
                i_2 = 0 as i32 as OPJ_INT32;
                while i_2 < width {
                    let mut t_3: OPJ_UINT32 = 0;
                    let mut z: OPJ_UINT32 = 0;
                    *mbr.offset(0 as i32 as isize) = *sig_0.offset(0 as i32 as isize);
                    let ref mut fresh24 = *mbr.offset(0 as i32 as isize);
                    *fresh24 = (*fresh24 as u32 | (prev >> 28 as i32) as u32) as OPJ_UINT32;
                    let ref mut fresh25 = *mbr.offset(0 as i32 as isize);
                    *fresh25 = (*fresh25 as u32
                        | (*sig_0.offset(0 as i32 as isize) << 4 as i32) as u32)
                        as OPJ_UINT32;
                    let ref mut fresh26 = *mbr.offset(0 as i32 as isize);
                    *fresh26 = (*fresh26 as u32
                        | (*sig_0.offset(0 as i32 as isize) >> 4 as i32) as u32)
                        as OPJ_UINT32;
                    let ref mut fresh27 = *mbr.offset(0 as i32 as isize);
                    *fresh27 = (*fresh27 as u32
                        | (*sig_0.offset(1 as i32 as isize) << 28 as i32) as u32)
                        as OPJ_UINT32;
                    prev = *sig_0.offset(0 as i32 as isize);
                    t_3 = *mbr.offset(0 as i32 as isize);
                    z = *mbr.offset(0 as i32 as isize);
                    z = (z as u32 | ((t_3 & 0x77777777 as OPJ_UINT32) << 1 as i32) as u32)
                        as OPJ_UINT32;
                    z = (z as u32 | ((t_3 & 0xeeeeeeee as OPJ_UINT32) >> 1 as i32) as u32)
                        as OPJ_UINT32;
                    *mbr.offset(0 as i32 as isize) = z & !*sig_0.offset(0 as i32 as isize);
                    i_2 = (i_2 as i32 + 8 as i32) as OPJ_INT32;
                    mbr = mbr.offset(1);
                    sig_0 = sig_0.offset(1);
                }
            }
            if y >= 8 as OPJ_INT32 {
                let mut cur_sig_0: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
                let mut cur_mbr: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
                let mut nxt_sig: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
                let mut nxt_mbr: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
                let mut prev_0: OPJ_UINT32 = 0;
                let mut val_15: OPJ_UINT32 = 0;
                let mut i_3: OPJ_INT32 = 0;
                cur_sig_0 = if y & 0x4 as OPJ_INT32 != 0 {
                    sigma2
                } else {
                    sigma1
                };
                cur_mbr = if y & 0x4 as OPJ_INT32 != 0 {
                    mbr2
                } else {
                    mbr1
                };
                nxt_sig = if y & 0x4 as OPJ_INT32 != 0 {
                    sigma1
                } else {
                    sigma2
                };
                prev_0 = 0 as OPJ_UINT32;
                i_3 = 0 as i32 as OPJ_INT32;
                while i_3 < width {
                    let mut t_4: OPJ_UINT32 = *nxt_sig.offset(0 as i32 as isize);
                    t_4 = (t_4 as u32 | (prev_0 >> 28 as i32) as u32) as OPJ_UINT32;
                    t_4 = (t_4 as u32 | (*nxt_sig.offset(0 as i32 as isize) << 4 as i32) as u32)
                        as OPJ_UINT32;
                    t_4 = (t_4 as u32 | (*nxt_sig.offset(0 as i32 as isize) >> 4 as i32) as u32)
                        as OPJ_UINT32;
                    t_4 = (t_4 as u32 | (*nxt_sig.offset(1 as i32 as isize) << 28 as i32) as u32)
                        as OPJ_UINT32;
                    prev_0 = *nxt_sig.offset(0 as i32 as isize);
                    if stripe_causal == 0 {
                        let ref mut fresh28 = *cur_mbr.offset(0 as i32 as isize);
                        *fresh28 = (*fresh28 as u32
                            | ((t_4 & 0x11111111 as OPJ_UINT32) << 3 as i32) as u32)
                            as OPJ_UINT32;
                    }
                    let ref mut fresh29 = *cur_mbr.offset(0 as i32 as isize);
                    *fresh29 = (*fresh29 as u32 & !*cur_sig_0.offset(0 as i32 as isize) as u32)
                        as OPJ_UINT32;
                    i_3 = (i_3 as i32 + 8 as i32) as OPJ_INT32;
                    cur_mbr = cur_mbr.offset(1);
                    cur_sig_0 = cur_sig_0.offset(1);
                    nxt_sig = nxt_sig.offset(1);
                }
                cur_sig_0 = if y & 0x4 as OPJ_INT32 != 0 {
                    sigma2
                } else {
                    sigma1
                };
                cur_mbr = if y & 0x4 as OPJ_INT32 != 0 {
                    mbr2
                } else {
                    mbr1
                };
                nxt_sig = if y & 0x4 as OPJ_INT32 != 0 {
                    sigma1
                } else {
                    sigma2
                };
                nxt_mbr = if y & 0x4 as OPJ_INT32 != 0 {
                    mbr1
                } else {
                    mbr2
                };
                val_15 = ((3 as u32) << p.wrapping_sub(2 as OPJ_UINT32)) as OPJ_UINT32;
                i_3 = 0 as i32 as OPJ_INT32;
                while i_3 < width {
                    let mut ux: OPJ_UINT32 = 0;
                    let mut tx: OPJ_UINT32 = 0;
                    let mut mbr_0: OPJ_UINT32 = *cur_mbr;
                    let mut new_sig: OPJ_UINT32 = 0 as OPJ_UINT32;
                    if mbr_0 != 0 {
                        let mut n: OPJ_INT32 = 0;
                        n = 0 as i32 as OPJ_INT32;
                        while n < 8 as OPJ_INT32 {
                            let mut col_mask_0: OPJ_UINT32 = 0;
                            let mut inv_sig: OPJ_UINT32 = 0;
                            let mut end: OPJ_INT32 = 0;
                            let mut j_0: OPJ_INT32 = 0;
                            let mut cwd_0: OPJ_UINT32 = frwd_fetch(&mut sigprop);
                            let mut cnt: OPJ_UINT32 = 0 as OPJ_UINT32;
                            let mut dp_0: *mut OPJ_UINT32 =
                                decoded_data.offset(((y - 8 as OPJ_INT32) * stride) as isize);
                            dp_0 = dp_0.offset((i_3 + n) as isize);
                            col_mask_0 = ((0xf as u32) << 4 as OPJ_INT32 * n) as OPJ_UINT32;
                            inv_sig = !*cur_sig_0.offset(0 as i32 as isize);
                            end = if n + 4 as OPJ_INT32 + i_3 < width {
                                n + 4 as OPJ_INT32
                            } else {
                                width - i_3
                            };
                            j_0 = n;
                            while j_0 < end {
                                let mut sample_mask_0: OPJ_UINT32 = 0;
                                if !(col_mask_0 & mbr_0 == 0 as OPJ_UINT32) {
                                    sample_mask_0 = 0x11111111 as OPJ_UINT32 & col_mask_0;
                                    if mbr_0 & sample_mask_0 != 0 {
                                        assert!(*dp_0.offset(0 as i32 as isize) == 0 as OPJ_UINT32);
                                        if cwd_0 & 1 as OPJ_UINT32 != 0 {
                                            let mut t_5: OPJ_UINT32 = 0;
                                            new_sig = (new_sig as u32 | sample_mask_0 as u32)
                                                as OPJ_UINT32;
                                            t_5 = ((0x32 as u32) << j_0 * 4 as OPJ_INT32)
                                                as OPJ_UINT32;
                                            mbr_0 = (mbr_0 as u32 | (t_5 & inv_sig) as u32)
                                                as OPJ_UINT32;
                                        }
                                        cwd_0 >>= 1 as i32;
                                        cnt = cnt.wrapping_add(1);
                                    }
                                    sample_mask_0 = (sample_mask_0 as u32)
                                        .wrapping_add(sample_mask_0 as u32)
                                        as OPJ_UINT32
                                        as OPJ_UINT32;
                                    if mbr_0 & sample_mask_0 != 0 {
                                        assert!(*dp_0.offset(stride as isize) == 0 as OPJ_UINT32);
                                        if cwd_0 & 1 as OPJ_UINT32 != 0 {
                                            let mut t_6: OPJ_UINT32 = 0;
                                            new_sig = (new_sig as u32 | sample_mask_0 as u32)
                                                as OPJ_UINT32;
                                            t_6 = ((0x74 as u32) << j_0 * 4 as OPJ_INT32)
                                                as OPJ_UINT32;
                                            mbr_0 = (mbr_0 as u32 | (t_6 & inv_sig) as u32)
                                                as OPJ_UINT32;
                                        }
                                        cwd_0 >>= 1 as i32;
                                        cnt = cnt.wrapping_add(1);
                                    }
                                    sample_mask_0 = (sample_mask_0 as u32)
                                        .wrapping_add(sample_mask_0 as u32)
                                        as OPJ_UINT32
                                        as OPJ_UINT32;
                                    if mbr_0 & sample_mask_0 != 0 {
                                        assert!(
                                            *dp_0.offset((2 as OPJ_INT32 * stride) as isize)
                                                == 0 as OPJ_UINT32
                                        );
                                        if cwd_0 & 1 as OPJ_UINT32 != 0 {
                                            let mut t_7: OPJ_UINT32 = 0;
                                            new_sig = (new_sig as u32 | sample_mask_0 as u32)
                                                as OPJ_UINT32;
                                            t_7 = ((0xe8 as u32) << j_0 * 4 as OPJ_INT32)
                                                as OPJ_UINT32;
                                            mbr_0 = (mbr_0 as u32 | (t_7 & inv_sig) as u32)
                                                as OPJ_UINT32;
                                        }
                                        cwd_0 >>= 1 as i32;
                                        cnt = cnt.wrapping_add(1);
                                    }
                                    sample_mask_0 = (sample_mask_0 as u32)
                                        .wrapping_add(sample_mask_0 as u32)
                                        as OPJ_UINT32
                                        as OPJ_UINT32;
                                    if mbr_0 & sample_mask_0 != 0 {
                                        assert!(
                                            *dp_0.offset((3 as OPJ_INT32 * stride) as isize)
                                                == 0 as OPJ_UINT32
                                        );
                                        if cwd_0 & 1 as OPJ_UINT32 != 0 {
                                            let mut t_8: OPJ_UINT32 = 0;
                                            new_sig = (new_sig as u32 | sample_mask_0 as u32)
                                                as OPJ_UINT32;
                                            t_8 = ((0xc0 as u32) << j_0 * 4 as OPJ_INT32)
                                                as OPJ_UINT32;
                                            mbr_0 = (mbr_0 as u32 | (t_8 & inv_sig) as u32)
                                                as OPJ_UINT32;
                                        }
                                        cwd_0 >>= 1 as i32;
                                        cnt = cnt.wrapping_add(1);
                                    }
                                }
                                j_0 += 1;
                                dp_0 = dp_0.offset(1);
                                col_mask_0 <<= 4 as i32;
                            }
                            if new_sig & (0xffff as OPJ_UINT32) << 4 as OPJ_INT32 * n != 0 {
                                let mut col_mask_1: OPJ_UINT32 = 0;
                                let mut j_1: OPJ_INT32 = 0;
                                let mut dp_1: *mut OPJ_UINT32 =
                                    decoded_data.offset(((y - 8 as OPJ_INT32) * stride) as isize);
                                dp_1 = dp_1.offset((i_3 + n) as isize);
                                col_mask_1 = ((0xf as u32) << 4 as OPJ_INT32 * n) as OPJ_UINT32;
                                j_1 = n;
                                while j_1 < end {
                                    let mut sample_mask_1: OPJ_UINT32 = 0;
                                    if !(col_mask_1 & new_sig == 0 as OPJ_UINT32) {
                                        sample_mask_1 = 0x11111111 as OPJ_UINT32 & col_mask_1;
                                        if new_sig & sample_mask_1 != 0 {
                                            assert!(
                                                *dp_1.offset(0 as i32 as isize) == 0 as OPJ_UINT32
                                            );
                                            let ref mut fresh30 = *dp_1.offset(0 as i32 as isize);
                                            *fresh30 = (*fresh30 as u32
                                                | ((cwd_0 & 1 as OPJ_UINT32) << 31 as i32 | val_15)
                                                    as u32)
                                                as OPJ_UINT32;
                                            cwd_0 >>= 1 as i32;
                                            cnt = cnt.wrapping_add(1);
                                        }
                                        sample_mask_1 = (sample_mask_1 as u32)
                                            .wrapping_add(sample_mask_1 as u32)
                                            as OPJ_UINT32
                                            as OPJ_UINT32;
                                        if new_sig & sample_mask_1 != 0 {
                                            assert!(
                                                *dp_1.offset(stride as isize) == 0 as OPJ_UINT32
                                            );
                                            let ref mut fresh31 = *dp_1.offset(stride as isize);
                                            *fresh31 = (*fresh31 as u32
                                                | ((cwd_0 & 1 as OPJ_UINT32) << 31 as i32 | val_15)
                                                    as u32)
                                                as OPJ_UINT32;
                                            cwd_0 >>= 1 as i32;
                                            cnt = cnt.wrapping_add(1);
                                        }
                                        sample_mask_1 = (sample_mask_1 as u32)
                                            .wrapping_add(sample_mask_1 as u32)
                                            as OPJ_UINT32
                                            as OPJ_UINT32;
                                        if new_sig & sample_mask_1 != 0 {
                                            assert!(
                                                *dp_1.offset((2 as OPJ_INT32 * stride) as isize)
                                                    == 0 as OPJ_UINT32
                                            );
                                            let ref mut fresh32 =
                                                *dp_1.offset((2 as OPJ_INT32 * stride) as isize);
                                            *fresh32 = (*fresh32 as u32
                                                | ((cwd_0 & 1 as OPJ_UINT32) << 31 as i32 | val_15)
                                                    as u32)
                                                as OPJ_UINT32;
                                            cwd_0 >>= 1 as i32;
                                            cnt = cnt.wrapping_add(1);
                                        }
                                        sample_mask_1 = (sample_mask_1 as u32)
                                            .wrapping_add(sample_mask_1 as u32)
                                            as OPJ_UINT32
                                            as OPJ_UINT32;
                                        if new_sig & sample_mask_1 != 0 {
                                            assert!(
                                                *dp_1.offset((3 as OPJ_INT32 * stride) as isize)
                                                    == 0 as OPJ_UINT32
                                            );
                                            let ref mut fresh33 =
                                                *dp_1.offset((3 as OPJ_INT32 * stride) as isize);
                                            *fresh33 = (*fresh33 as u32
                                                | ((cwd_0 & 1 as OPJ_UINT32) << 31 as i32 | val_15)
                                                    as u32)
                                                as OPJ_UINT32;
                                            cwd_0 >>= 1 as i32;
                                            cnt = cnt.wrapping_add(1);
                                        }
                                    }
                                    j_1 += 1;
                                    dp_1 = dp_1.offset(1);
                                    col_mask_1 <<= 4 as i32;
                                }
                            }
                            frwd_advance(&mut sigprop, cnt);
                            cnt = 0 as OPJ_UINT32;
                            if n == 4 as OPJ_INT32 {
                                let mut t_9: OPJ_UINT32 = new_sig >> 28 as i32;
                                t_9 = (t_9 as u32
                                    | ((t_9 & 0xe as OPJ_UINT32) >> 1 as i32
                                        | (t_9 & 7 as OPJ_UINT32) << 1 as i32)
                                        as u32) as OPJ_UINT32;
                                let ref mut fresh34 = *cur_mbr.offset(1 as i32 as isize);
                                *fresh34 = (*fresh34 as u32
                                    | (t_9 & !*cur_sig_0.offset(1 as i32 as isize)) as u32)
                                    as OPJ_UINT32;
                            }
                            n = (n as i32 + 4 as i32) as OPJ_INT32;
                        }
                    }
                    new_sig = (new_sig as u32 | *cur_sig_0.offset(0 as i32 as isize) as u32)
                        as OPJ_UINT32;
                    ux = (new_sig & 0x88888888 as OPJ_UINT32) >> 3 as i32;
                    tx = ux | ux << 4 as i32 | ux >> 4 as i32;
                    if i_3 > 0 as OPJ_INT32 {
                        let ref mut fresh35 = *nxt_mbr.offset(-(1 as i32) as isize);
                        *fresh35 = (*fresh35 as u32
                            | (ux << 28 as i32 & !*nxt_sig.offset(-(1 as i32) as isize)) as u32)
                            as OPJ_UINT32;
                    }
                    let ref mut fresh36 = *nxt_mbr.offset(0 as i32 as isize);
                    *fresh36 = (*fresh36 as u32 | (tx & !*nxt_sig.offset(0 as i32 as isize)) as u32)
                        as OPJ_UINT32;
                    let ref mut fresh37 = *nxt_mbr.offset(1 as i32 as isize);
                    *fresh37 = (*fresh37 as u32
                        | (ux >> 28 as i32 & !*nxt_sig.offset(1 as i32 as isize)) as u32)
                        as OPJ_UINT32;
                    i_3 = (i_3 as i32 + 8 as i32) as OPJ_INT32;
                    cur_sig_0 = cur_sig_0.offset(1);
                    cur_mbr = cur_mbr.offset(1);
                    nxt_sig = nxt_sig.offset(1);
                    nxt_mbr = nxt_mbr.offset(1);
                }
                cur_sig_0 = if y & 0x4 as OPJ_INT32 != 0 {
                    sigma2
                } else {
                    sigma1
                };
                ptr::write_bytes(
                    cur_sig_0 as *mut ::core::ffi::c_void,
                    0u8,
                    (((width as OPJ_UINT32).wrapping_add(7 as OPJ_UINT32) >> 3 as i32)
                        .wrapping_add(1 as OPJ_UINT32)
                        << 2 as i32) as usize,
                );
            }
        }
    }
    if num_passes > 1 as OPJ_UINT32 {
        let mut st: OPJ_INT32 = 0;
        let mut y_0: OPJ_INT32 = 0;
        if num_passes > 2 as OPJ_UINT32
            && (height & 3 as OPJ_INT32 == 1 as OPJ_INT32
                || height & 3 as OPJ_INT32 == 2 as OPJ_INT32)
        {
            let mut cur_sig_1: *mut OPJ_UINT32 = if height & 0x4 as OPJ_INT32 != 0 {
                sigma2
            } else {
                sigma1
            };
            let mut dpp_0: *mut OPJ_UINT32 =
                decoded_data.offset(((height & 0xfffffc as OPJ_INT32) * stride) as isize);
            let mut half_0: OPJ_UINT32 = (1 as OPJ_UINT32) << p.wrapping_sub(2 as OPJ_UINT32);
            let mut i_4: OPJ_INT32 = 0;
            i_4 = 0 as i32 as OPJ_INT32;
            while i_4 < width {
                let mut cwd_1: OPJ_UINT32 = rev_fetch_mrp(&mut magref);
                let fresh38 = cur_sig_1;
                cur_sig_1 = cur_sig_1.offset(1);
                let mut sig_1: OPJ_UINT32 = *fresh38;
                let mut col_mask_2: OPJ_UINT32 = 0xf as OPJ_UINT32;
                let mut dp_2: *mut OPJ_UINT32 = dpp_0.offset(i_4 as isize);
                if sig_1 != 0 {
                    let mut j_2: i32 = 0;
                    j_2 = 0 as i32;
                    while j_2 < 8 as i32 {
                        if sig_1 & col_mask_2 != 0 {
                            let mut sample_mask_2: OPJ_UINT32 =
                                0x11111111 as OPJ_UINT32 & col_mask_2;
                            if sig_1 & sample_mask_2 != 0 {
                                let mut sym_3: OPJ_UINT32 = 0;
                                assert!(*dp_2.offset(0 as i32 as isize) != 0 as OPJ_UINT32);
                                sym_3 = cwd_1 & 1 as OPJ_UINT32;
                                let ref mut fresh39 = *dp_2.offset(0 as i32 as isize);
                                *fresh39 = (*fresh39 as u32
                                    ^ ((1 as OPJ_UINT32).wrapping_sub(sym_3)
                                        << p.wrapping_sub(1 as OPJ_UINT32))
                                        as u32)
                                    as OPJ_UINT32;
                                let ref mut fresh40 = *dp_2.offset(0 as i32 as isize);
                                *fresh40 = (*fresh40 as u32 | half_0 as u32) as OPJ_UINT32;
                                cwd_1 >>= 1 as i32;
                            }
                            sample_mask_2 =
                                (sample_mask_2 as u32).wrapping_add(sample_mask_2 as u32)
                                    as OPJ_UINT32 as OPJ_UINT32;
                            if sig_1 & sample_mask_2 != 0 {
                                let mut sym_4: OPJ_UINT32 = 0;
                                assert!(*dp_2.offset(stride as isize) != 0 as OPJ_UINT32);
                                sym_4 = cwd_1 & 1 as OPJ_UINT32;
                                let ref mut fresh41 = *dp_2.offset(stride as isize);
                                *fresh41 = (*fresh41 as u32
                                    ^ ((1 as OPJ_UINT32).wrapping_sub(sym_4)
                                        << p.wrapping_sub(1 as OPJ_UINT32))
                                        as u32)
                                    as OPJ_UINT32;
                                let ref mut fresh42 = *dp_2.offset(stride as isize);
                                *fresh42 = (*fresh42 as u32 | half_0 as u32) as OPJ_UINT32;
                                cwd_1 >>= 1 as i32;
                            }
                            sample_mask_2 =
                                (sample_mask_2 as u32).wrapping_add(sample_mask_2 as u32)
                                    as OPJ_UINT32 as OPJ_UINT32;
                            if sig_1 & sample_mask_2 != 0 {
                                let mut sym_5: OPJ_UINT32 = 0;
                                assert!(
                                    *dp_2.offset((2 as OPJ_INT32 * stride) as isize)
                                        != 0 as OPJ_UINT32
                                );
                                sym_5 = cwd_1 & 1 as OPJ_UINT32;
                                let ref mut fresh43 =
                                    *dp_2.offset((2 as OPJ_INT32 * stride) as isize);
                                *fresh43 = (*fresh43 as u32
                                    ^ ((1 as OPJ_UINT32).wrapping_sub(sym_5)
                                        << p.wrapping_sub(1 as OPJ_UINT32))
                                        as u32)
                                    as OPJ_UINT32;
                                let ref mut fresh44 =
                                    *dp_2.offset((2 as OPJ_INT32 * stride) as isize);
                                *fresh44 = (*fresh44 as u32 | half_0 as u32) as OPJ_UINT32;
                                cwd_1 >>= 1 as i32;
                            }
                            sample_mask_2 =
                                (sample_mask_2 as u32).wrapping_add(sample_mask_2 as u32)
                                    as OPJ_UINT32 as OPJ_UINT32;
                            if sig_1 & sample_mask_2 != 0 {
                                let mut sym_6: OPJ_UINT32 = 0;
                                assert!(
                                    *dp_2.offset((3 as OPJ_INT32 * stride) as isize)
                                        != 0 as OPJ_UINT32
                                );
                                sym_6 = cwd_1 & 1 as OPJ_UINT32;
                                let ref mut fresh45 =
                                    *dp_2.offset((3 as OPJ_INT32 * stride) as isize);
                                *fresh45 = (*fresh45 as u32
                                    ^ ((1 as OPJ_UINT32).wrapping_sub(sym_6)
                                        << p.wrapping_sub(1 as OPJ_UINT32))
                                        as u32)
                                    as OPJ_UINT32;
                                let ref mut fresh46 =
                                    *dp_2.offset((3 as OPJ_INT32 * stride) as isize);
                                *fresh46 = (*fresh46 as u32 | half_0 as u32) as OPJ_UINT32;
                                cwd_1 >>= 1 as i32;
                            }
                            sample_mask_2 =
                                (sample_mask_2 as u32).wrapping_add(sample_mask_2 as u32)
                                    as OPJ_UINT32 as OPJ_UINT32;
                        }
                        col_mask_2 <<= 4 as i32;
                        j_2 += 1;
                        dp_2 = dp_2.offset(1);
                    }
                }
                rev_advance_mrp(&mut magref, population_count(sig_1));
                i_4 = (i_4 as i32 + 8 as i32) as OPJ_INT32;
            }
        }
        if height & 3 as OPJ_INT32 == 1 as OPJ_INT32 || height & 3 as OPJ_INT32 == 2 as OPJ_INT32 {
            let mut sig_2: *mut OPJ_UINT32 = if height & 0x4 as OPJ_INT32 != 0 {
                sigma2
            } else {
                sigma1
            };
            let mut mbr_1: *mut OPJ_UINT32 = if height & 0x4 as OPJ_INT32 != 0 {
                mbr2
            } else {
                mbr1
            };
            let mut prev_1: OPJ_UINT32 = 0 as OPJ_UINT32;
            let mut i_5: OPJ_INT32 = 0;
            i_5 = 0 as i32 as OPJ_INT32;
            while i_5 < width {
                let mut t_10: OPJ_UINT32 = 0;
                let mut z_0: OPJ_UINT32 = 0;
                *mbr_1.offset(0 as i32 as isize) = *sig_2.offset(0 as i32 as isize);
                let ref mut fresh47 = *mbr_1.offset(0 as i32 as isize);
                *fresh47 = (*fresh47 as u32 | (prev_1 >> 28 as i32) as u32) as OPJ_UINT32;
                let ref mut fresh48 = *mbr_1.offset(0 as i32 as isize);
                *fresh48 = (*fresh48 as u32 | (*sig_2.offset(0 as i32 as isize) << 4 as i32) as u32)
                    as OPJ_UINT32;
                let ref mut fresh49 = *mbr_1.offset(0 as i32 as isize);
                *fresh49 = (*fresh49 as u32 | (*sig_2.offset(0 as i32 as isize) >> 4 as i32) as u32)
                    as OPJ_UINT32;
                let ref mut fresh50 = *mbr_1.offset(0 as i32 as isize);
                *fresh50 = (*fresh50 as u32
                    | (*sig_2.offset(1 as i32 as isize) << 28 as i32) as u32)
                    as OPJ_UINT32;
                prev_1 = *sig_2.offset(0 as i32 as isize);
                t_10 = *mbr_1.offset(0 as i32 as isize);
                z_0 = *mbr_1.offset(0 as i32 as isize);
                z_0 = (z_0 as u32 | ((t_10 & 0x77777777 as OPJ_UINT32) << 1 as i32) as u32)
                    as OPJ_UINT32;
                z_0 = (z_0 as u32 | ((t_10 & 0xeeeeeeee as OPJ_UINT32) >> 1 as i32) as u32)
                    as OPJ_UINT32;
                *mbr_1.offset(0 as i32 as isize) = z_0 & !*sig_2.offset(0 as i32 as isize);
                i_5 = (i_5 as i32 + 8 as i32) as OPJ_INT32;
                mbr_1 = mbr_1.offset(1);
                sig_2 = sig_2.offset(1);
            }
        }
        st = height;
        st = (st as i32
            - (if height > 6 as OPJ_INT32 {
                (height + 1 as OPJ_INT32 & 3 as OPJ_INT32) + 3 as OPJ_INT32
            } else {
                height
            }) as i32) as OPJ_INT32;
        y_0 = st;
        while y_0 < height {
            let mut cur_sig_2: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
            let mut cur_mbr_0: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
            let mut nxt_sig_0: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
            let mut nxt_mbr_0: *mut OPJ_UINT32 = ::core::ptr::null_mut::<OPJ_UINT32>();
            let mut val_16: OPJ_UINT32 = 0;
            let mut i_6: OPJ_INT32 = 0;
            let mut pattern: OPJ_UINT32 = 0xffffffff as OPJ_UINT32;
            if height - y_0 == 3 as OPJ_INT32 {
                pattern = 0x77777777 as u32 as OPJ_UINT32;
            } else if height - y_0 == 2 as OPJ_INT32 {
                pattern = 0x33333333 as u32 as OPJ_UINT32;
            } else if height - y_0 == 1 as OPJ_INT32 {
                pattern = 0x11111111 as u32 as OPJ_UINT32;
            }
            if height - y_0 > 4 as OPJ_INT32 {
                let mut prev_2: OPJ_UINT32 = 0 as OPJ_UINT32;
                let mut i_7: OPJ_INT32 = 0;
                cur_sig_2 = if y_0 & 0x4 as OPJ_INT32 != 0 {
                    sigma2
                } else {
                    sigma1
                };
                cur_mbr_0 = if y_0 & 0x4 as OPJ_INT32 != 0 {
                    mbr2
                } else {
                    mbr1
                };
                nxt_sig_0 = if y_0 & 0x4 as OPJ_INT32 != 0 {
                    sigma1
                } else {
                    sigma2
                };
                i_7 = 0 as i32 as OPJ_INT32;
                while i_7 < width {
                    let mut t_11: OPJ_UINT32 = *nxt_sig_0.offset(0 as i32 as isize);
                    t_11 = (t_11 as u32 | (prev_2 >> 28 as i32) as u32) as OPJ_UINT32;
                    t_11 = (t_11 as u32 | (*nxt_sig_0.offset(0 as i32 as isize) << 4 as i32) as u32)
                        as OPJ_UINT32;
                    t_11 = (t_11 as u32 | (*nxt_sig_0.offset(0 as i32 as isize) >> 4 as i32) as u32)
                        as OPJ_UINT32;
                    t_11 = (t_11 as u32
                        | (*nxt_sig_0.offset(1 as i32 as isize) << 28 as i32) as u32)
                        as OPJ_UINT32;
                    prev_2 = *nxt_sig_0.offset(0 as i32 as isize);
                    if stripe_causal == 0 {
                        let ref mut fresh51 = *cur_mbr_0.offset(0 as i32 as isize);
                        *fresh51 = (*fresh51 as u32
                            | ((t_11 & 0x11111111 as OPJ_UINT32) << 3 as i32) as u32)
                            as OPJ_UINT32;
                    }
                    let ref mut fresh52 = *cur_mbr_0.offset(0 as i32 as isize);
                    *fresh52 = (*fresh52 as u32 & !*cur_sig_2.offset(0 as i32 as isize) as u32)
                        as OPJ_UINT32;
                    i_7 = (i_7 as i32 + 8 as i32) as OPJ_INT32;
                    cur_mbr_0 = cur_mbr_0.offset(1);
                    cur_sig_2 = cur_sig_2.offset(1);
                    nxt_sig_0 = nxt_sig_0.offset(1);
                }
            }
            cur_sig_2 = if y_0 & 0x4 as OPJ_INT32 != 0 {
                sigma2
            } else {
                sigma1
            };
            cur_mbr_0 = if y_0 & 0x4 as OPJ_INT32 != 0 {
                mbr2
            } else {
                mbr1
            };
            nxt_sig_0 = if y_0 & 0x4 as OPJ_INT32 != 0 {
                sigma1
            } else {
                sigma2
            };
            nxt_mbr_0 = if y_0 & 0x4 as OPJ_INT32 != 0 {
                mbr1
            } else {
                mbr2
            };
            val_16 = ((3 as u32) << p.wrapping_sub(2 as OPJ_UINT32)) as OPJ_UINT32;
            i_6 = 0 as i32 as OPJ_INT32;
            while i_6 < width {
                let mut mbr_2: OPJ_UINT32 = *cur_mbr_0 & pattern;
                let mut new_sig_0: OPJ_UINT32 = 0 as OPJ_UINT32;
                let mut ux_0: OPJ_UINT32 = 0;
                let mut tx_0: OPJ_UINT32 = 0;
                if mbr_2 != 0 {
                    let mut n_0: OPJ_INT32 = 0;
                    n_0 = 0 as i32 as OPJ_INT32;
                    while n_0 < 8 as OPJ_INT32 {
                        let mut col_mask_3: OPJ_UINT32 = 0;
                        let mut inv_sig_0: OPJ_UINT32 = 0;
                        let mut end_0: OPJ_INT32 = 0;
                        let mut j_3: OPJ_INT32 = 0;
                        let mut cwd_2: OPJ_UINT32 = frwd_fetch(&mut sigprop);
                        let mut cnt_0: OPJ_UINT32 = 0 as OPJ_UINT32;
                        let mut dp_3: *mut OPJ_UINT32 =
                            decoded_data.offset((y_0 * stride) as isize);
                        dp_3 = dp_3.offset((i_6 + n_0) as isize);
                        col_mask_3 = ((0xf as u32) << 4 as OPJ_INT32 * n_0) as OPJ_UINT32;
                        inv_sig_0 = !*cur_sig_2.offset(0 as i32 as isize) & pattern;
                        end_0 = if n_0 + 4 as OPJ_INT32 + i_6 < width {
                            n_0 + 4 as OPJ_INT32
                        } else {
                            width - i_6
                        };
                        j_3 = n_0;
                        while j_3 < end_0 {
                            let mut sample_mask_3: OPJ_UINT32 = 0;
                            if !(col_mask_3 & mbr_2 == 0 as OPJ_UINT32) {
                                sample_mask_3 = 0x11111111 as OPJ_UINT32 & col_mask_3;
                                if mbr_2 & sample_mask_3 != 0 {
                                    assert!(*dp_3.offset(0 as i32 as isize) == 0 as OPJ_UINT32);
                                    if cwd_2 & 1 as OPJ_UINT32 != 0 {
                                        let mut t_12: OPJ_UINT32 = 0;
                                        new_sig_0 =
                                            (new_sig_0 as u32 | sample_mask_3 as u32) as OPJ_UINT32;
                                        t_12 =
                                            ((0x32 as u32) << j_3 * 4 as OPJ_INT32) as OPJ_UINT32;
                                        mbr_2 = (mbr_2 as u32 | (t_12 & inv_sig_0) as u32)
                                            as OPJ_UINT32;
                                    }
                                    cwd_2 >>= 1 as i32;
                                    cnt_0 = cnt_0.wrapping_add(1);
                                }
                                sample_mask_3 = (sample_mask_3 as u32)
                                    .wrapping_add(sample_mask_3 as u32)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if mbr_2 & sample_mask_3 != 0 {
                                    assert!(*dp_3.offset(stride as isize) == 0 as OPJ_UINT32);
                                    if cwd_2 & 1 as OPJ_UINT32 != 0 {
                                        let mut t_13: OPJ_UINT32 = 0;
                                        new_sig_0 =
                                            (new_sig_0 as u32 | sample_mask_3 as u32) as OPJ_UINT32;
                                        t_13 =
                                            ((0x74 as u32) << j_3 * 4 as OPJ_INT32) as OPJ_UINT32;
                                        mbr_2 = (mbr_2 as u32 | (t_13 & inv_sig_0) as u32)
                                            as OPJ_UINT32;
                                    }
                                    cwd_2 >>= 1 as i32;
                                    cnt_0 = cnt_0.wrapping_add(1);
                                }
                                sample_mask_3 = (sample_mask_3 as u32)
                                    .wrapping_add(sample_mask_3 as u32)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if mbr_2 & sample_mask_3 != 0 {
                                    assert!(
                                        *dp_3.offset((2 as OPJ_INT32 * stride) as isize)
                                            == 0 as OPJ_UINT32
                                    );
                                    if cwd_2 & 1 as OPJ_UINT32 != 0 {
                                        let mut t_14: OPJ_UINT32 = 0;
                                        new_sig_0 =
                                            (new_sig_0 as u32 | sample_mask_3 as u32) as OPJ_UINT32;
                                        t_14 =
                                            ((0xe8 as u32) << j_3 * 4 as OPJ_INT32) as OPJ_UINT32;
                                        mbr_2 = (mbr_2 as u32 | (t_14 & inv_sig_0) as u32)
                                            as OPJ_UINT32;
                                    }
                                    cwd_2 >>= 1 as i32;
                                    cnt_0 = cnt_0.wrapping_add(1);
                                }
                                sample_mask_3 = (sample_mask_3 as u32)
                                    .wrapping_add(sample_mask_3 as u32)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if mbr_2 & sample_mask_3 != 0 {
                                    assert!(
                                        *dp_3.offset((3 as OPJ_INT32 * stride) as isize)
                                            == 0 as OPJ_UINT32
                                    );
                                    if cwd_2 & 1 as OPJ_UINT32 != 0 {
                                        let mut t_15: OPJ_UINT32 = 0;
                                        new_sig_0 =
                                            (new_sig_0 as u32 | sample_mask_3 as u32) as OPJ_UINT32;
                                        t_15 =
                                            ((0xc0 as u32) << j_3 * 4 as OPJ_INT32) as OPJ_UINT32;
                                        mbr_2 = (mbr_2 as u32 | (t_15 & inv_sig_0) as u32)
                                            as OPJ_UINT32;
                                    }
                                    cwd_2 >>= 1 as i32;
                                    cnt_0 = cnt_0.wrapping_add(1);
                                }
                            }
                            j_3 += 1;
                            dp_3 = dp_3.offset(1);
                            col_mask_3 <<= 4 as i32;
                        }
                        if new_sig_0 & (0xffff as OPJ_UINT32) << 4 as OPJ_INT32 * n_0 != 0 {
                            let mut col_mask_4: OPJ_UINT32 = 0;
                            let mut j_4: OPJ_INT32 = 0;
                            let mut dp_4: *mut OPJ_UINT32 =
                                decoded_data.offset((y_0 * stride) as isize);
                            dp_4 = dp_4.offset((i_6 + n_0) as isize);
                            col_mask_4 = ((0xf as u32) << 4 as OPJ_INT32 * n_0) as OPJ_UINT32;
                            j_4 = n_0;
                            while j_4 < end_0 {
                                let mut sample_mask_4: OPJ_UINT32 = 0;
                                if !(col_mask_4 & new_sig_0 == 0 as OPJ_UINT32) {
                                    sample_mask_4 = 0x11111111 as OPJ_UINT32 & col_mask_4;
                                    if new_sig_0 & sample_mask_4 != 0 {
                                        assert!(*dp_4.offset(0 as i32 as isize) == 0 as OPJ_UINT32);
                                        let ref mut fresh53 = *dp_4.offset(0 as i32 as isize);
                                        *fresh53 = (*fresh53 as u32
                                            | ((cwd_2 & 1 as OPJ_UINT32) << 31 as i32 | val_16)
                                                as u32)
                                            as OPJ_UINT32;
                                        cwd_2 >>= 1 as i32;
                                        cnt_0 = cnt_0.wrapping_add(1);
                                    }
                                    sample_mask_4 = (sample_mask_4 as u32)
                                        .wrapping_add(sample_mask_4 as u32)
                                        as OPJ_UINT32
                                        as OPJ_UINT32;
                                    if new_sig_0 & sample_mask_4 != 0 {
                                        assert!(*dp_4.offset(stride as isize) == 0 as OPJ_UINT32);
                                        let ref mut fresh54 = *dp_4.offset(stride as isize);
                                        *fresh54 = (*fresh54 as u32
                                            | ((cwd_2 & 1 as OPJ_UINT32) << 31 as i32 | val_16)
                                                as u32)
                                            as OPJ_UINT32;
                                        cwd_2 >>= 1 as i32;
                                        cnt_0 = cnt_0.wrapping_add(1);
                                    }
                                    sample_mask_4 = (sample_mask_4 as u32)
                                        .wrapping_add(sample_mask_4 as u32)
                                        as OPJ_UINT32
                                        as OPJ_UINT32;
                                    if new_sig_0 & sample_mask_4 != 0 {
                                        assert!(
                                            *dp_4.offset((2 as OPJ_INT32 * stride) as isize)
                                                == 0 as OPJ_UINT32
                                        );
                                        let ref mut fresh55 =
                                            *dp_4.offset((2 as OPJ_INT32 * stride) as isize);
                                        *fresh55 = (*fresh55 as u32
                                            | ((cwd_2 & 1 as OPJ_UINT32) << 31 as i32 | val_16)
                                                as u32)
                                            as OPJ_UINT32;
                                        cwd_2 >>= 1 as i32;
                                        cnt_0 = cnt_0.wrapping_add(1);
                                    }
                                    sample_mask_4 = (sample_mask_4 as u32)
                                        .wrapping_add(sample_mask_4 as u32)
                                        as OPJ_UINT32
                                        as OPJ_UINT32;
                                    if new_sig_0 & sample_mask_4 != 0 {
                                        assert!(
                                            *dp_4.offset((3 as OPJ_INT32 * stride) as isize)
                                                == 0 as OPJ_UINT32
                                        );
                                        let ref mut fresh56 =
                                            *dp_4.offset((3 as OPJ_INT32 * stride) as isize);
                                        *fresh56 = (*fresh56 as u32
                                            | ((cwd_2 & 1 as OPJ_UINT32) << 31 as i32 | val_16)
                                                as u32)
                                            as OPJ_UINT32;
                                        cwd_2 >>= 1 as i32;
                                        cnt_0 = cnt_0.wrapping_add(1);
                                    }
                                }
                                j_4 += 1;
                                dp_4 = dp_4.offset(1);
                                col_mask_4 <<= 4 as i32;
                            }
                        }
                        frwd_advance(&mut sigprop, cnt_0);
                        cnt_0 = 0 as OPJ_UINT32;
                        if n_0 == 4 as OPJ_INT32 {
                            let mut t_16: OPJ_UINT32 = new_sig_0 >> 28 as i32;
                            t_16 = (t_16 as u32
                                | ((t_16 & 0xe as OPJ_UINT32) >> 1 as i32
                                    | (t_16 & 7 as OPJ_UINT32) << 1 as i32)
                                    as u32) as OPJ_UINT32;
                            let ref mut fresh57 = *cur_mbr_0.offset(1 as i32 as isize);
                            *fresh57 = (*fresh57 as u32
                                | (t_16 & !*cur_sig_2.offset(1 as i32 as isize)) as u32)
                                as OPJ_UINT32;
                        }
                        n_0 = (n_0 as i32 + 4 as i32) as OPJ_INT32;
                    }
                }
                new_sig_0 =
                    (new_sig_0 as u32 | *cur_sig_2.offset(0 as i32 as isize) as u32) as OPJ_UINT32;
                ux_0 = (new_sig_0 & 0x88888888 as OPJ_UINT32) >> 3 as i32;
                tx_0 = ux_0 | ux_0 << 4 as i32 | ux_0 >> 4 as i32;
                if i_6 > 0 as OPJ_INT32 {
                    let ref mut fresh58 = *nxt_mbr_0.offset(-(1 as i32) as isize);
                    *fresh58 = (*fresh58 as u32
                        | (ux_0 << 28 as i32 & !*nxt_sig_0.offset(-(1 as i32) as isize)) as u32)
                        as OPJ_UINT32;
                }
                let ref mut fresh59 = *nxt_mbr_0.offset(0 as i32 as isize);
                *fresh59 = (*fresh59 as u32 | (tx_0 & !*nxt_sig_0.offset(0 as i32 as isize)) as u32)
                    as OPJ_UINT32;
                let ref mut fresh60 = *nxt_mbr_0.offset(1 as i32 as isize);
                *fresh60 = (*fresh60 as u32
                    | (ux_0 >> 28 as i32 & !*nxt_sig_0.offset(1 as i32 as isize)) as u32)
                    as OPJ_UINT32;
                i_6 = (i_6 as i32 + 8 as i32) as OPJ_INT32;
                cur_sig_2 = cur_sig_2.offset(1);
                cur_mbr_0 = cur_mbr_0.offset(1);
                nxt_sig_0 = nxt_sig_0.offset(1);
                nxt_mbr_0 = nxt_mbr_0.offset(1);
            }
            y_0 = (y_0 as i32 + 4 as i32) as OPJ_INT32;
        }
    }
    let mut x_1: OPJ_INT32 = 0;
    let mut y_1: OPJ_INT32 = 0;
    y_1 = 0 as i32 as OPJ_INT32;
    while y_1 < height {
        let mut sp_0: *mut OPJ_INT32 =
            (decoded_data as *mut OPJ_INT32).offset((y_1 * stride) as isize);
        x_1 = 0 as i32 as OPJ_INT32;
        while x_1 < width {
            let mut val_17: OPJ_INT32 = *sp_0 & 0x7fffffff as OPJ_INT32;
            *sp_0 = if *sp_0 as OPJ_UINT32 & 0x80000000 as OPJ_UINT32 != 0 {
                -val_17
            } else {
                val_17
            };
            x_1 += 1;
            sp_0 = sp_0.offset(1);
        }
        y_1 += 1;
    }
    return OPJ_TRUE;
}
