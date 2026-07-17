use super::*;
use std::alloc::{alloc, alloc_zeroed, dealloc, realloc, Layout};
use std::mem::{align_of, size_of};
use std::ptr;

// Translation scaffold for OpenJPEG core module `opj_malloc`.

/// Original C function: `opj_aligned_alloc_n` (openjpeg/src/lib/openjp2/opj_malloc.c:43).
pub unsafe fn opj_aligned_alloc_n(alignment: usize, size: usize) -> OpjStubField {
    debug_assert!(alignment != 0 && (alignment & (alignment - 1)) == 0);
    debug_assert!(alignment >= size_of::<*mut u8>());

    if size == 0 {
        return 0;
    }

    let header_size = 4 * size_of::<usize>();
    let Some(overhead) = alignment
        .checked_sub(1)
        .and_then(|v| v.checked_add(header_size))
    else {
        return 0;
    };
    let Some(total_size) = size.checked_add(overhead) else {
        return 0;
    };
    let Ok(layout) = Layout::from_size_align(total_size, alignment) else {
        return 0;
    };

    let base = alloc(layout);
    if base.is_null() {
        return 0;
    }

    let aligned_addr = (base as usize + header_size + alignment - 1) & !(alignment - 1);
    let header = (aligned_addr - header_size) as *mut usize;
    *header.add(0) = base as usize;
    *header.add(1) = total_size;
    *header.add(2) = alignment;
    *header.add(3) = size;

    aligned_addr
}

/// Original C function: `opj_aligned_realloc_n` (openjpeg/src/lib/openjp2/opj_malloc.c:107).
pub unsafe fn opj_aligned_realloc_n(
    ptr: OpjStubField,
    alignment: usize,
    new_size: usize,
) -> OpjStubField {
    debug_assert!(alignment != 0 && (alignment & (alignment - 1)) == 0);
    debug_assert!(alignment >= size_of::<*mut u8>());

    if new_size == 0 {
        return 0;
    }
    if ptr == 0 {
        return opj_aligned_alloc_n(alignment, new_size);
    }

    // Rust deallocation needs the original layout, so aligned realloc is
    // implemented as allocate/copy/free instead of platform realloc.
    let header_size = 4 * size_of::<usize>();
    let header = (ptr - header_size) as *mut usize;
    let old_size = *header.add(3);
    let new_ptr = opj_aligned_alloc_n(alignment, new_size);
    if new_ptr == 0 {
        return 0;
    }

    ptr::copy_nonoverlapping(ptr as *const u8, new_ptr as *mut u8, old_size.min(new_size));
    opj_aligned_free(ptr);
    new_ptr
}

/// Original C function: `opj_malloc` (openjpeg/src/lib/openjp2/opj_malloc.c:191).
pub unsafe fn opj_malloc(size: usize) -> OpjStubField {
    if size == 0 {
        return 0;
    }

    let header_size = 2 * size_of::<usize>();
    let Some(total_size) = size.checked_add(header_size) else {
        return 0;
    };
    let alignment = align_of::<usize>();
    let Ok(layout) = Layout::from_size_align(total_size, alignment) else {
        return 0;
    };

    let base = alloc(layout);
    if base.is_null() {
        return 0;
    }

    let header = base as *mut usize;
    *header.add(0) = total_size;
    *header.add(1) = alignment;

    base.add(header_size) as OpjStubField
}

/// Original C function: `opj_calloc` (openjpeg/src/lib/openjp2/opj_malloc.c:198).
pub unsafe fn opj_calloc(num: usize, size: usize) -> OpjStubField {
    if num == 0 || size == 0 {
        return 0;
    }

    let Some(bytes) = num.checked_mul(size) else {
        return 0;
    };
    let header_size = 2 * size_of::<usize>();
    let Some(total_size) = bytes.checked_add(header_size) else {
        return 0;
    };
    let alignment = align_of::<usize>();
    let Ok(layout) = Layout::from_size_align(total_size, alignment) else {
        return 0;
    };

    let base = alloc_zeroed(layout);
    if base.is_null() {
        return 0;
    }

    let header = base as *mut usize;
    *header.add(0) = total_size;
    *header.add(1) = alignment;

    base.add(header_size) as OpjStubField
}

/// Original C function: `opj_aligned_malloc` (openjpeg/src/lib/openjp2/opj_malloc.c:207).
pub unsafe fn opj_aligned_malloc(size: usize) -> OpjStubField {
    opj_aligned_alloc_n(16, size)
}

/// Original C function: `opj_aligned_realloc` (openjpeg/src/lib/openjp2/opj_malloc.c:211).
pub unsafe fn opj_aligned_realloc(ptr: OpjStubField, size: usize) -> OpjStubField {
    opj_aligned_realloc_n(ptr, 16, size)
}

/// Original C function: `opj_aligned_32_malloc` (openjpeg/src/lib/openjp2/opj_malloc.c:216).
pub unsafe fn opj_aligned_32_malloc(size: usize) -> OpjStubField {
    opj_aligned_alloc_n(32, size)
}

/// Original C function: `opj_aligned_32_realloc` (openjpeg/src/lib/openjp2/opj_malloc.c:220).
pub unsafe fn opj_aligned_32_realloc(ptr: OpjStubField, size: usize) -> OpjStubField {
    opj_aligned_realloc_n(ptr, 32, size)
}

/// Original C function: `opj_aligned_free` (openjpeg/src/lib/openjp2/opj_malloc.c:225).
pub unsafe fn opj_aligned_free(ptr: OpjStubField) {
    if ptr == 0 {
        return;
    }

    let header_size = 4 * size_of::<usize>();
    let header = (ptr - header_size) as *mut usize;
    let base = *header.add(0) as *mut u8;
    let total_size = *header.add(1);
    let alignment = *header.add(2);
    if let Ok(layout) = Layout::from_size_align(total_size, alignment) {
        dealloc(base, layout);
    }
}

/// Original C function: `opj_realloc` (openjpeg/src/lib/openjp2/opj_malloc.c:239).
pub unsafe fn opj_realloc(ptr: OpjStubField, new_size: usize) -> OpjStubField {
    if new_size == 0 {
        return 0;
    }
    if ptr == 0 {
        return opj_malloc(new_size);
    }

    let header_size = 2 * size_of::<usize>();
    let header = (ptr - header_size) as *mut usize;
    let old_total_size = *header.add(0);
    let alignment = *header.add(1);
    let Some(new_total_size) = new_size.checked_add(header_size) else {
        return 0;
    };
    let Ok(layout) = Layout::from_size_align(old_total_size, alignment) else {
        return 0;
    };

    let base = header as *mut u8;
    let new_base = realloc(base, layout, new_total_size);
    if new_base.is_null() {
        return 0;
    }

    let new_header = new_base as *mut usize;
    *new_header.add(0) = new_total_size;
    *new_header.add(1) = alignment;

    new_base.add(header_size) as OpjStubField
}

/// Original C function: `opj_free` (openjpeg/src/lib/openjp2/opj_malloc.c:246).
pub unsafe fn opj_free(ptr: OpjStubField) {
    if ptr == 0 {
        return;
    }

    let header_size = 2 * size_of::<usize>();
    let header = (ptr - header_size) as *mut usize;
    let total_size = *header.add(0);
    let alignment = *header.add(1);
    if let Ok(layout) = Layout::from_size_align(total_size, alignment) {
        dealloc(header as *mut u8, layout);
    }
}
