//! Shared helpers and constants ported from the OpenJPEG headers.
//!
//! Translated from the OpenJPEG core module `opj_includes`.

// Translation scaffold for OpenJPEG core module `opj_includes`.

/// Original C function: `opj_lrintf` (openjpeg/src/lib/openjp2/opj_includes.h:176).
///
/// Matches C `lrintf`, which rounds to nearest with ties to even (the default
/// IEEE-754 rounding mode) — not Rust's `f32::round`, which rounds ties away
/// from zero and would produce off-by-one samples versus the reference decoder.
pub fn opj_lrintf(f: f32) -> isize {
    f.round_ties_even() as isize
}
