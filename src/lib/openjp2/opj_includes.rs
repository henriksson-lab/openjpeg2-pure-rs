use super::*;

// Translation scaffold for OpenJPEG core module `opj_includes`.

/// Original C function: `opj_lrintf` (openjpeg/src/lib/openjp2/opj_includes.h:176).
pub unsafe fn opj_lrintf(f: f32) -> isize {
    f.round() as isize
}
