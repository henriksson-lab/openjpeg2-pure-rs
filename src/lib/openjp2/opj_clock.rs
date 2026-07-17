use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

// Translation scaffold for OpenJPEG core module `opj_clock`.

/// Original C function: `opj_clock` (openjpeg/src/lib/openjp2/opj_clock.c:42).
pub unsafe fn opj_clock() -> f64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs_f64(),
        Err(error) => -error.duration().as_secs_f64(),
    }
}
