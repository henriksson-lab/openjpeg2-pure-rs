use super::*;

// Translation scaffold for OpenJPEG core module `opj_intmath`.

/// Original C function: `opj_int_min` (openjpeg/src/lib/openjp2/opj_intmath.h:56).
pub unsafe fn opj_int_min(a: i32, b: i32) -> i32 {
    if a < b {
        a
    } else {
        b
    }
}

/// Original C function: `opj_uint_min` (openjpeg/src/lib/openjp2/opj_intmath.h:65).
pub unsafe fn opj_uint_min(a: u32, b: u32) -> u32 {
    if a < b {
        a
    } else {
        b
    }
}

/// Original C function: `opj_int_max` (openjpeg/src/lib/openjp2/opj_intmath.h:74).
pub unsafe fn opj_int_max(a: i32, b: i32) -> i32 {
    if a > b {
        a
    } else {
        b
    }
}

/// Original C function: `opj_uint_max` (openjpeg/src/lib/openjp2/opj_intmath.h:83).
pub unsafe fn opj_uint_max(a: u32, b: u32) -> u32 {
    if a > b {
        a
    } else {
        b
    }
}

/// Original C function: `opj_uint_adds` (openjpeg/src/lib/openjp2/opj_intmath.h:92).
pub unsafe fn opj_uint_adds(a: u32, b: u32) -> u32 {
    let sum = u64::from(a) + u64::from(b);
    ((-((sum >> 32) as i32)) as u32) | (sum as u32)
}

/// Original C function: `opj_uint_subs` (openjpeg/src/lib/openjp2/opj_intmath.h:102).
pub unsafe fn opj_uint_subs(a: u32, b: u32) -> u32 {
    if a >= b {
        a - b
    } else {
        0
    }
}

/// Original C function: `opj_int_clamp` (openjpeg/src/lib/openjp2/opj_intmath.h:116).
pub unsafe fn opj_int_clamp(a: i32, min: i32, max: i32) -> i32 {
    if a < min {
        return min;
    }
    if a > max {
        return max;
    }
    a
}

/// Original C function: `opj_int64_clamp` (openjpeg/src/lib/openjp2/opj_intmath.h:137).
pub unsafe fn opj_int64_clamp(a: i64, min: i64, max: i64) -> i64 {
    if a < min {
        return min;
    }
    if a > max {
        return max;
    }
    a
}

/// Original C function: `opj_int_abs` (openjpeg/src/lib/openjp2/opj_intmath.h:152).
pub unsafe fn opj_int_abs(a: i32) -> i32 {
    if a < 0 {
        a.wrapping_neg()
    } else {
        a
    }
}

/// Original C function: `opj_int_ceildiv` (openjpeg/src/lib/openjp2/opj_intmath.h:160).
pub unsafe fn opj_int_ceildiv(a: i32, b: i32) -> i32 {
    assert!(b != 0);
    ((i64::from(a) + i64::from(b) - 1) / i64::from(b)) as i32
}

/// Original C function: `opj_uint_ceildiv` (openjpeg/src/lib/openjp2/opj_intmath.h:170).
pub unsafe fn opj_uint_ceildiv(a: u32, b: u32) -> u32 {
    assert!(b != 0);
    ((u64::from(a) + u64::from(b) - 1) / u64::from(b)) as u32
}

/// Original C function: `opj_uint64_ceildiv_res_uint32` (openjpeg/src/lib/openjp2/opj_intmath.h:180).
pub unsafe fn opj_uint64_ceildiv_res_uint32(a: u64, b: u64) -> u32 {
    assert!(b != 0);
    a.wrapping_add(b).wrapping_sub(1).wrapping_div(b) as u32
}

/// Original C function: `opj_int_ceildivpow2` (openjpeg/src/lib/openjp2/opj_intmath.h:191).
pub unsafe fn opj_int_ceildivpow2(a: i32, b: i32) -> i32 {
    ((i64::from(a) + (1_i64 << b) - 1) >> b) as i32
}

/// Original C function: `opj_int64_ceildivpow2` (openjpeg/src/lib/openjp2/opj_intmath.h:200).
pub unsafe fn opj_int64_ceildivpow2(a: i64, b: i32) -> i32 {
    ((a + (1_i64 << b) - 1) >> b) as i32
}

/// Original C function: `opj_uint_ceildivpow2` (openjpeg/src/lib/openjp2/opj_intmath.h:209).
pub unsafe fn opj_uint_ceildivpow2(a: u32, b: u32) -> u32 {
    ((u64::from(a) + (1_u64 << b) - 1) >> b) as u32
}

/// Original C function: `opj_int_floordivpow2` (openjpeg/src/lib/openjp2/opj_intmath.h:218).
pub unsafe fn opj_int_floordivpow2(a: i32, b: i32) -> i32 {
    a >> b
}

/// Original C function: `opj_uint_floordivpow2` (openjpeg/src/lib/openjp2/opj_intmath.h:227).
pub unsafe fn opj_uint_floordivpow2(a: u32, b: u32) -> u32 {
    a >> b
}

/// Original C function: `opj_int_floorlog2` (openjpeg/src/lib/openjp2/opj_intmath.h:236).
pub unsafe fn opj_int_floorlog2(mut a: i32) -> i32 {
    let mut l = 0;
    while a > 1 {
        l += 1;
        a >>= 1;
    }
    l
}

/// Original C function: `opj_uint_floorlog2` (openjpeg/src/lib/openjp2/opj_intmath.h:248).
pub unsafe fn opj_uint_floorlog2(mut a: u32) -> u32 {
    let mut l = 0;
    while a > 1 {
        l += 1;
        a >>= 1;
    }
    l
}

/// Original C function: `opj_int_fix_mul` (openjpeg/src/lib/openjp2/opj_intmath.h:263).
pub unsafe fn opj_int_fix_mul(a: i32, b: i32) -> i32 {
    let temp = i64::from(a) * i64::from(b) + 4096;
    assert!((temp >> 13) <= i64::from(i32::MAX));
    assert!((temp >> 13) >= i64::from(i32::MIN));
    (temp >> 13) as i32
}

/// Original C function: `opj_int_fix_mul_t1` (openjpeg/src/lib/openjp2/opj_intmath.h:276).
pub unsafe fn opj_int_fix_mul_t1(a: i32, b: i32) -> i32 {
    const T1_NMSEDEC_FRACBITS: i32 = 7 - 1;
    const SHIFT: i32 = 13 + 11 - T1_NMSEDEC_FRACBITS;

    let temp = i64::from(a) * i64::from(b) + 4096;
    assert!((temp >> SHIFT) <= i64::from(i32::MAX));
    assert!((temp >> SHIFT) >= i64::from(i32::MIN));
    (temp >> SHIFT) as i32
}

/// Original C function: `opj_int_add_no_overflow` (openjpeg/src/lib/openjp2/opj_intmath.h:297).
pub unsafe fn opj_int_add_no_overflow(a: i32, b: i32) -> i32 {
    (a as u32).wrapping_add(b as u32) as i32
}

/// Original C function: `opj_int_sub_no_overflow` (openjpeg/src/lib/openjp2/opj_intmath.h:316).
pub unsafe fn opj_int_sub_no_overflow(a: i32, b: i32) -> i32 {
    (a as u32).wrapping_sub(b as u32) as i32
}
