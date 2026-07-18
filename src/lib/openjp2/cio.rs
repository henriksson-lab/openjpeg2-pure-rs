use super::*;
use core::ffi::c_void;
use core::mem::size_of;
use core::ptr;

// Translation scaffold for OpenJPEG core module `cio`.

pub const OPJ_J2K_STREAM_CHUNK_SIZE: usize = 0x100000;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StreamMode {
    #[default]
    Unconfigured,
    Input,
    Output,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StreamStatus {
    pub mode: StreamMode,
    pub end: bool,
    pub error: bool,
}

pub type opj_stream_read_fn =
    unsafe fn(p_buffer: *mut c_void, p_nb_bytes: usize, p_user_data: *mut c_void) -> usize;
pub type opj_stream_write_fn =
    unsafe fn(p_buffer: *mut c_void, p_nb_bytes: usize, p_user_data: *mut c_void) -> usize;
pub type opj_stream_skip_fn = unsafe fn(p_nb_bytes: i64, p_user_data: *mut c_void) -> i64;
pub type opj_stream_seek_fn = unsafe fn(p_nb_bytes: i64, p_user_data: *mut c_void) -> bool;
pub type opj_stream_free_user_data_fn = unsafe fn(p_user_data: *mut c_void);
pub type opj_stream_skip_internal_fn =
    unsafe fn(p_stream: &mut Stream, p_size: i64, p_event_mgr: *mut event::opj_event_mgr) -> i64;
pub type opj_stream_seek_internal_fn =
    unsafe fn(p_stream: &mut Stream, p_size: i64, p_event_mgr: *mut event::opj_event_mgr) -> bool;

#[derive(Clone, Copy, Debug)]
pub enum StreamReadOp {
    Legacy(opj_stream_read_fn),
}

#[derive(Clone, Copy, Debug)]
pub enum StreamWriteOp {
    Legacy(opj_stream_write_fn),
}

#[derive(Clone, Copy, Debug)]
pub enum StreamSkipOp {
    Legacy(opj_stream_skip_fn),
}

#[derive(Clone, Copy, Debug)]
pub enum StreamSeekOp {
    Legacy(opj_stream_seek_fn),
}

#[derive(Debug, Default)]
pub struct Stream {
    /// C type: `void *`
    pub m_user_data: *mut c_void,
    /// C type: `opj_stream_free_user_data_fn`
    pub m_free_user_data_fn: Option<opj_stream_free_user_data_fn>,
    /// C type: `u64`
    pub m_user_data_length: u64,
    /// C type: `opj_stream_read_fn`
    pub m_read_fn: Option<StreamReadOp>,
    /// C type: `opj_stream_write_fn`
    pub m_write_fn: Option<StreamWriteOp>,
    /// C type: `opj_stream_skip_fn`
    pub m_skip_fn: Option<StreamSkipOp>,
    /// C type: `opj_stream_seek_fn`
    pub m_seek_fn: Option<StreamSeekOp>,
    pub m_stored_data: Vec<u8>,
    /// C type: `u8 *`
    pub m_current_data: *mut u8,
    /// C type: `i64(*)(struct Stream *, i64, struct opj_event_mgr *)`
    pub m_opj_skip: Option<opj_stream_skip_internal_fn>,
    /// C type: `OPJ_BOOL(*)(struct Stream *, i64, struct opj_event_mgr *)`; Rust returns `bool`.
    pub m_opj_seek: Option<opj_stream_seek_internal_fn>,
    /// C type: `usize`
    pub m_bytes_in_buffer: usize,
    /// C type: `i64`
    pub m_byte_offset: i64,
    /// C type: `usize`
    pub m_buffer_size: usize,
    pub m_status: StreamStatus,
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Some(free_user_data_fn) = self.m_free_user_data_fn {
            unsafe {
                free_user_data_fn(self.m_user_data);
            }
        }
    }
}

/// Original C function: `opj_write_bytes_BE` (openjpeg/src/lib/openjp2/cio.c:47).
pub unsafe fn opj_write_bytes_be(p_buffer: *mut u8, p_value: u32, p_nb_bytes: u32) {
    assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    let bytes = p_value.to_ne_bytes();
    ptr::copy_nonoverlapping(
        bytes.as_ptr().add(size_of::<u32>() - p_nb_bytes as usize),
        p_buffer,
        p_nb_bytes as usize,
    );
}

/// Original C function: `opj_write_bytes_LE` (openjpeg/src/lib/openjp2/cio.c:58).
pub unsafe fn opj_write_bytes_le(p_buffer: *mut u8, p_value: u32, p_nb_bytes: u32) {
    assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    let bytes = p_value.to_ne_bytes();
    let mut i: u32 = 0;
    while i < p_nb_bytes {
        *p_buffer.add(i as usize) = bytes[p_nb_bytes as usize - 1 - i as usize];
        i += 1;
    }
}

/// Original C function: `opj_read_bytes_BE` (openjpeg/src/lib/openjp2/cio.c:71).
pub unsafe fn opj_read_bytes_be(p_buffer: *const u8, p_value: *mut u32, p_nb_bytes: u32) {
    assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    let mut bytes = [0u8; 4];
    ptr::copy_nonoverlapping(
        p_buffer,
        bytes
            .as_mut_ptr()
            .add(size_of::<u32>() - p_nb_bytes as usize),
        p_nb_bytes as usize,
    );
    *p_value = u32::from_ne_bytes(bytes);
}

/// Original C function: `opj_read_bytes_LE` (openjpeg/src/lib/openjp2/cio.c:82).
pub unsafe fn opj_read_bytes_le(p_buffer: *const u8, p_value: *mut u32, p_nb_bytes: u32) {
    assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    let mut bytes = [0u8; 4];
    let mut i: u32 = 0;
    while i < p_nb_bytes {
        bytes[p_nb_bytes as usize - 1 - i as usize] = *p_buffer.add(i as usize);
        i += 1;
    }
    *p_value = u32::from_ne_bytes(bytes);
}

/// Original C function: `opj_write_double_BE` (openjpeg/src/lib/openjp2/cio.c:96).
pub unsafe fn opj_write_double_be(p_buffer: *mut u8, p_value: f64) {
    let bytes = p_value.to_ne_bytes();
    ptr::copy_nonoverlapping(bytes.as_ptr(), p_buffer, size_of::<f64>());
}

/// Original C function: `opj_write_double_LE` (openjpeg/src/lib/openjp2/cio.c:102).
pub unsafe fn opj_write_double_le(p_buffer: *mut u8, p_value: f64) {
    let bytes = p_value.to_ne_bytes();
    let mut i: u32 = 0;
    while (i as usize) < size_of::<f64>() {
        *p_buffer.add(i as usize) = bytes[size_of::<f64>() - 1 - i as usize];
        i += 1;
    }
}

/// Original C function: `opj_read_double_BE` (openjpeg/src/lib/openjp2/cio.c:112).
pub unsafe fn opj_read_double_be(p_buffer: *const u8, p_value: *mut f64) {
    let mut bytes = [0u8; 8];
    ptr::copy_nonoverlapping(p_buffer, bytes.as_mut_ptr(), size_of::<f64>());
    *p_value = f64::from_ne_bytes(bytes);
}

/// Original C function: `opj_read_double_LE` (openjpeg/src/lib/openjp2/cio.c:118).
pub unsafe fn opj_read_double_le(p_buffer: *const u8, p_value: *mut f64) {
    let mut bytes = [0u8; 8];
    let mut i: u32 = 0;
    while (i as usize) < size_of::<f64>() {
        bytes[size_of::<f64>() - 1 - i as usize] = *p_buffer.add(i as usize);
        i += 1;
    }
    *p_value = f64::from_ne_bytes(bytes);
}

/// Original C function: `opj_write_float_BE` (openjpeg/src/lib/openjp2/cio.c:127).
pub unsafe fn opj_write_float_be(p_buffer: *mut u8, p_value: f32) {
    let bytes = p_value.to_ne_bytes();
    ptr::copy_nonoverlapping(bytes.as_ptr(), p_buffer, size_of::<f32>());
}

/// Original C function: `opj_write_float_LE` (openjpeg/src/lib/openjp2/cio.c:133).
pub unsafe fn opj_write_float_le(p_buffer: *mut u8, p_value: f32) {
    let bytes = p_value.to_ne_bytes();
    let mut i: u32 = 0;
    while (i as usize) < size_of::<f32>() {
        *p_buffer.add(i as usize) = bytes[size_of::<f32>() - 1 - i as usize];
        i += 1;
    }
}

/// Original C function: `opj_read_float_BE` (openjpeg/src/lib/openjp2/cio.c:143).
pub unsafe fn opj_read_float_be(p_buffer: *const u8, p_value: *mut f32) {
    let mut bytes = [0u8; 4];
    ptr::copy_nonoverlapping(p_buffer, bytes.as_mut_ptr(), size_of::<f32>());
    *p_value = f32::from_ne_bytes(bytes);
}

/// Original C function: `opj_read_float_LE` (openjpeg/src/lib/openjp2/cio.c:149).
pub unsafe fn opj_read_float_le(p_buffer: *const u8, p_value: *mut f32) {
    let mut bytes = [0u8; 4];
    let mut i: u32 = 0;
    while (i as usize) < size_of::<f32>() {
        bytes[size_of::<f32>() - 1 - i as usize] = *p_buffer.add(i as usize);
        i += 1;
    }
    *p_value = f32::from_ne_bytes(bytes);
}

/// Original C function: `opj_stream_create` (openjpeg/src/lib/openjp2/cio.c:158).
pub fn opj_stream_create(p_buffer_size: usize, l_is_input: bool) -> Option<Box<Stream>> {
    let mut l_stream = Box::new(Stream::default());

    l_stream.m_buffer_size = p_buffer_size;
    l_stream.m_stored_data = vec![0; p_buffer_size];
    if l_stream.m_stored_data.is_empty() && p_buffer_size != 0 {
        return None;
    }

    l_stream.m_current_data = l_stream.m_stored_data.as_mut_ptr();

    if l_is_input {
        l_stream.m_status.mode = StreamMode::Input;
        l_stream.m_opj_skip = Some(opj_stream_read_skip);
        l_stream.m_opj_seek = Some(opj_stream_read_seek);
    } else {
        l_stream.m_status.mode = StreamMode::Output;
        l_stream.m_opj_skip = Some(opj_stream_write_skip);
        l_stream.m_opj_seek = Some(opj_stream_write_seek);
    }

    Some(l_stream)
}

/// Original C function: `opj_stream_default_create` (openjpeg/src/lib/openjp2/cio.c:191).
pub fn opj_stream_default_create(l_is_input: bool) -> Option<Box<Stream>> {
    opj_stream_create(OPJ_J2K_STREAM_CHUNK_SIZE, l_is_input)
}

/// Original C function: `opj_stream_set_read_function` (openjpeg/src/lib/openjp2/cio.c:213).
pub fn opj_stream_set_read_function(stream: &mut Stream, read_fn: Option<opj_stream_read_fn>) {
    if stream.m_status.mode == StreamMode::Input {
        stream.m_read_fn = read_fn.map(StreamReadOp::Legacy);
    }
}

/// Original C function: `opj_stream_set_seek_function` (openjpeg/src/lib/openjp2/cio.c:225).
pub fn opj_stream_set_seek_function(stream: &mut Stream, seek_fn: Option<opj_stream_seek_fn>) {
    stream.m_seek_fn = seek_fn.map(StreamSeekOp::Legacy);
}

/// Original C function: `opj_stream_set_write_function` (openjpeg/src/lib/openjp2/cio.c:236).
pub fn opj_stream_set_write_function(stream: &mut Stream, write_fn: Option<opj_stream_write_fn>) {
    if stream.m_status.mode == StreamMode::Output {
        stream.m_write_fn = write_fn.map(StreamWriteOp::Legacy);
    }
}

/// Original C function: `opj_stream_set_skip_function` (openjpeg/src/lib/openjp2/cio.c:248).
pub fn opj_stream_set_skip_function(stream: &mut Stream, skip_fn: Option<opj_stream_skip_fn>) {
    stream.m_skip_fn = skip_fn.map(StreamSkipOp::Legacy);
}

/// Original C function: `opj_stream_set_user_data` (openjpeg/src/lib/openjp2/cio.c:260).
pub fn opj_stream_set_user_data(
    stream: &mut Stream,
    p_data: *mut c_void,
    p_function: Option<opj_stream_free_user_data_fn>,
) {
    stream.m_user_data = p_data;
    stream.m_free_user_data_fn = p_function;
}

/// Original C function: `opj_stream_set_user_data_length` (openjpeg/src/lib/openjp2/cio.c:271).
pub fn opj_stream_set_user_data_length(stream: &mut Stream, data_length: u64) {
    stream.m_user_data_length = data_length;
}

/// Original C function: `opj_stream_read_data` (openjpeg/src/lib/openjp2/cio.c:281).
pub unsafe fn opj_stream_read_data(
    p_stream: *mut Stream,
    mut p_buffer: *mut u8,
    mut p_size: usize,
    p_event_mgr: *mut event::opj_event_mgr,
) -> usize {
    let mut l_read_nb_bytes: usize = 0;
    if (*p_stream).m_bytes_in_buffer >= p_size {
        ptr::copy_nonoverlapping((*p_stream).m_current_data, p_buffer, p_size);
        (*p_stream).m_current_data = (*p_stream).m_current_data.add(p_size);
        (*p_stream).m_bytes_in_buffer -= p_size;
        l_read_nb_bytes += p_size;
        (*p_stream).m_byte_offset += p_size as i64;
        return l_read_nb_bytes;
    }

    if (*p_stream).m_status.end {
        l_read_nb_bytes += (*p_stream).m_bytes_in_buffer;
        ptr::copy_nonoverlapping(
            (*p_stream).m_current_data,
            p_buffer,
            (*p_stream).m_bytes_in_buffer,
        );
        (*p_stream).m_current_data = (*p_stream)
            .m_current_data
            .add((*p_stream).m_bytes_in_buffer);
        (*p_stream).m_byte_offset += (*p_stream).m_bytes_in_buffer as i64;
        (*p_stream).m_bytes_in_buffer = 0;
        return if l_read_nb_bytes != 0 {
            l_read_nb_bytes
        } else {
            usize::MAX
        };
    }

    if (*p_stream).m_bytes_in_buffer != 0 {
        l_read_nb_bytes += (*p_stream).m_bytes_in_buffer;
        ptr::copy_nonoverlapping(
            (*p_stream).m_current_data,
            p_buffer,
            (*p_stream).m_bytes_in_buffer,
        );
        (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();
        p_buffer = p_buffer.add((*p_stream).m_bytes_in_buffer);
        p_size -= (*p_stream).m_bytes_in_buffer;
        (*p_stream).m_byte_offset += (*p_stream).m_bytes_in_buffer as i64;
        (*p_stream).m_bytes_in_buffer = 0;
    } else {
        (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();
    }

    loop {
        if p_size < (*p_stream).m_buffer_size {
            (*p_stream).m_bytes_in_buffer = if let Some(read_op) = (*p_stream).m_read_fn {
                match read_op {
                    StreamReadOp::Legacy(read_fn) => read_fn(
                        (*p_stream).m_stored_data.as_mut_ptr() as *mut c_void,
                        (*p_stream).m_buffer_size,
                        (*p_stream).m_user_data,
                    ),
                }
            } else {
                usize::MAX
            };

            if (*p_stream).m_bytes_in_buffer == usize::MAX {
                event::opj_event_msg(
                    p_event_mgr,
                    event::EventKind::Info,
                    c"Stream reached its end !\n".as_ptr(),
                );

                (*p_stream).m_bytes_in_buffer = 0;
                (*p_stream).m_status.end = true;
                return if l_read_nb_bytes != 0 {
                    l_read_nb_bytes
                } else {
                    usize::MAX
                };
            } else if (*p_stream).m_bytes_in_buffer < p_size {
                l_read_nb_bytes += (*p_stream).m_bytes_in_buffer;
                ptr::copy_nonoverlapping(
                    (*p_stream).m_current_data,
                    p_buffer,
                    (*p_stream).m_bytes_in_buffer,
                );
                (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();
                p_buffer = p_buffer.add((*p_stream).m_bytes_in_buffer);
                p_size -= (*p_stream).m_bytes_in_buffer;
                (*p_stream).m_byte_offset += (*p_stream).m_bytes_in_buffer as i64;
                (*p_stream).m_bytes_in_buffer = 0;
            } else {
                l_read_nb_bytes += p_size;
                ptr::copy_nonoverlapping((*p_stream).m_current_data, p_buffer, p_size);
                (*p_stream).m_current_data = (*p_stream).m_current_data.add(p_size);
                (*p_stream).m_bytes_in_buffer -= p_size;
                (*p_stream).m_byte_offset += p_size as i64;
                return l_read_nb_bytes;
            }
        } else {
            (*p_stream).m_bytes_in_buffer = if let Some(read_op) = (*p_stream).m_read_fn {
                match read_op {
                    StreamReadOp::Legacy(read_fn) => {
                        read_fn(p_buffer as *mut c_void, p_size, (*p_stream).m_user_data)
                    }
                }
            } else {
                usize::MAX
            };

            if (*p_stream).m_bytes_in_buffer == usize::MAX {
                event::opj_event_msg(
                    p_event_mgr,
                    event::EventKind::Info,
                    c"Stream reached its end !\n".as_ptr(),
                );

                (*p_stream).m_bytes_in_buffer = 0;
                (*p_stream).m_status.end = true;
                return if l_read_nb_bytes != 0 {
                    l_read_nb_bytes
                } else {
                    usize::MAX
                };
            } else if (*p_stream).m_bytes_in_buffer < p_size {
                l_read_nb_bytes += (*p_stream).m_bytes_in_buffer;
                (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();
                p_buffer = p_buffer.add((*p_stream).m_bytes_in_buffer);
                p_size -= (*p_stream).m_bytes_in_buffer;
                (*p_stream).m_byte_offset += (*p_stream).m_bytes_in_buffer as i64;
                (*p_stream).m_bytes_in_buffer = 0;
            } else {
                l_read_nb_bytes += (*p_stream).m_bytes_in_buffer;
                (*p_stream).m_byte_offset += (*p_stream).m_bytes_in_buffer as i64;
                (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();
                (*p_stream).m_bytes_in_buffer = 0;
                return l_read_nb_bytes;
            }
        }
    }
}

/// Original C function: `opj_stream_write_data` (openjpeg/src/lib/openjp2/cio.c:385).
pub unsafe fn opj_stream_write_data(
    p_stream: *mut Stream,
    mut p_buffer: *const u8,
    mut p_size: usize,
    p_event_mgr: *mut event::opj_event_mgr,
) -> usize {
    let mut l_write_nb_bytes: usize = 0;

    if (*p_stream).m_status.error {
        return usize::MAX;
    }

    loop {
        let l_remaining_bytes = (*p_stream).m_buffer_size - (*p_stream).m_bytes_in_buffer;

        if l_remaining_bytes >= p_size {
            ptr::copy_nonoverlapping(p_buffer, (*p_stream).m_current_data, p_size);

            (*p_stream).m_current_data = (*p_stream).m_current_data.add(p_size);
            (*p_stream).m_bytes_in_buffer += p_size;
            l_write_nb_bytes += p_size;
            (*p_stream).m_byte_offset += p_size as i64;

            return l_write_nb_bytes;
        }

        if l_remaining_bytes != 0 {
            l_write_nb_bytes += l_remaining_bytes;

            ptr::copy_nonoverlapping(p_buffer, (*p_stream).m_current_data, l_remaining_bytes);

            (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();

            p_buffer = p_buffer.add(l_remaining_bytes);
            p_size -= l_remaining_bytes;
            (*p_stream).m_bytes_in_buffer += l_remaining_bytes;
            (*p_stream).m_byte_offset += l_remaining_bytes as i64;
        }

        if !opj_stream_flush(&mut *p_stream, p_event_mgr) {
            return usize::MAX;
        }
    }
}

/// Original C function: `opj_stream_flush` (openjpeg/src/lib/openjp2/cio.c:433).
pub unsafe fn opj_stream_flush(
    p_stream: &mut Stream,
    p_event_mgr: *mut event::opj_event_mgr,
) -> bool {
    (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();

    while (*p_stream).m_bytes_in_buffer != 0 {
        let l_current_write_nb_bytes = if let Some(write_op) = (*p_stream).m_write_fn {
            match write_op {
                StreamWriteOp::Legacy(write_fn) => write_fn(
                    (*p_stream).m_current_data as *mut c_void,
                    (*p_stream).m_bytes_in_buffer,
                    (*p_stream).m_user_data,
                ),
            }
        } else {
            usize::MAX
        };

        if l_current_write_nb_bytes == usize::MAX {
            (*p_stream).m_status.error = true;
            event::opj_event_msg(
                p_event_mgr,
                event::EventKind::Info,
                c"Error on writing stream!\n".as_ptr(),
            );

            return false;
        }

        (*p_stream).m_current_data = (*p_stream).m_current_data.add(l_current_write_nb_bytes);
        (*p_stream).m_bytes_in_buffer -= l_current_write_nb_bytes;
    }

    (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();

    true
}

/// Original C function: `opj_stream_read_skip` (openjpeg/src/lib/openjp2/cio.c:463).
pub unsafe fn opj_stream_read_skip(
    p_stream: &mut Stream,
    mut p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> i64 {
    let mut l_skip_nb_bytes: i64 = 0;

    assert!(p_size >= 0);

    if (*p_stream).m_bytes_in_buffer >= p_size as usize {
        (*p_stream).m_current_data = (*p_stream).m_current_data.add(p_size as usize);
        (*p_stream).m_bytes_in_buffer -= p_size as usize;
        l_skip_nb_bytes += p_size;
        (*p_stream).m_byte_offset += l_skip_nb_bytes;
        return l_skip_nb_bytes;
    }

    if (*p_stream).m_status.end {
        l_skip_nb_bytes += (*p_stream).m_bytes_in_buffer as i64;
        (*p_stream).m_current_data = (*p_stream)
            .m_current_data
            .add((*p_stream).m_bytes_in_buffer);
        (*p_stream).m_bytes_in_buffer = 0;
        (*p_stream).m_byte_offset += l_skip_nb_bytes;
        return if l_skip_nb_bytes != 0 {
            l_skip_nb_bytes
        } else {
            -1
        };
    }

    if (*p_stream).m_bytes_in_buffer != 0 {
        l_skip_nb_bytes += (*p_stream).m_bytes_in_buffer as i64;
        (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();
        p_size -= (*p_stream).m_bytes_in_buffer as i64;
        (*p_stream).m_bytes_in_buffer = 0;
    }

    while p_size > 0 {
        if ((*p_stream).m_byte_offset + l_skip_nb_bytes + p_size) as u64
            > (*p_stream).m_user_data_length
        {
            event::opj_event_msg(
                p_event_mgr,
                event::EventKind::Info,
                c"Stream reached its end !\n".as_ptr(),
            );

            (*p_stream).m_byte_offset += l_skip_nb_bytes;
            l_skip_nb_bytes =
                ((*p_stream).m_user_data_length - (*p_stream).m_byte_offset as u64) as i64;

            opj_stream_read_seek(p_stream, (*p_stream).m_user_data_length as i64, p_event_mgr);
            (*p_stream).m_status.end = true;

            return if l_skip_nb_bytes != 0 {
                l_skip_nb_bytes
            } else {
                -1
            };
        }

        let l_current_skip_nb_bytes = if let Some(skip_op) = (*p_stream).m_skip_fn {
            match skip_op {
                StreamSkipOp::Legacy(skip_fn) => skip_fn(p_size, (*p_stream).m_user_data),
            }
        } else {
            -1
        };
        if l_current_skip_nb_bytes == -1 {
            event::opj_event_msg(
                p_event_mgr,
                event::EventKind::Info,
                c"Stream reached its end !\n".as_ptr(),
            );

            (*p_stream).m_status.end = true;
            (*p_stream).m_byte_offset += l_skip_nb_bytes;
            return if l_skip_nb_bytes != 0 {
                l_skip_nb_bytes
            } else {
                -1
            };
        }
        p_size -= l_current_skip_nb_bytes;
        l_skip_nb_bytes += l_current_skip_nb_bytes;
    }

    (*p_stream).m_byte_offset += l_skip_nb_bytes;

    l_skip_nb_bytes
}

/// Original C function: `opj_stream_write_skip` (openjpeg/src/lib/openjp2/cio.c:538).
pub unsafe fn opj_stream_write_skip(
    p_stream: &mut Stream,
    mut p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> i64 {
    let mut l_skip_nb_bytes: i64 = 0;

    if (*p_stream).m_status.error {
        return -1;
    }

    if !opj_stream_flush(p_stream, p_event_mgr) {
        (*p_stream).m_status.error = true;
        (*p_stream).m_bytes_in_buffer = 0;
        return -1;
    }

    while p_size > 0 {
        let l_current_skip_nb_bytes = if let Some(skip_op) = (*p_stream).m_skip_fn {
            match skip_op {
                StreamSkipOp::Legacy(skip_fn) => skip_fn(p_size, (*p_stream).m_user_data),
            }
        } else {
            -1
        };

        if l_current_skip_nb_bytes == -1 {
            event::opj_event_msg(
                p_event_mgr,
                event::EventKind::Info,
                c"Stream error!\n".as_ptr(),
            );

            (*p_stream).m_status.error = true;
            (*p_stream).m_byte_offset += l_skip_nb_bytes;
            return if l_skip_nb_bytes != 0 {
                l_skip_nb_bytes
            } else {
                -1
            };
        }
        p_size -= l_current_skip_nb_bytes;
        l_skip_nb_bytes += l_current_skip_nb_bytes;
    }

    (*p_stream).m_byte_offset += l_skip_nb_bytes;

    l_skip_nb_bytes
}

/// Original C function: `opj_stream_tell` (openjpeg/src/lib/openjp2/cio.c:579).
pub fn opj_stream_tell(p_stream: &Stream) -> i64 {
    p_stream.m_byte_offset
}

/// Original C function: `opj_stream_get_number_byte_left` (openjpeg/src/lib/openjp2/cio.c:584).
pub fn opj_stream_get_number_byte_left(p_stream: &Stream) -> i64 {
    assert!(p_stream.m_byte_offset >= 0);
    assert!(p_stream.m_user_data_length >= p_stream.m_byte_offset as u64);
    if p_stream.m_user_data_length != 0 {
        p_stream.m_user_data_length as i64 - p_stream.m_byte_offset
    } else {
        0
    }
}

/// Original C function: `opj_stream_skip` (openjpeg/src/lib/openjp2/cio.c:593).
pub unsafe fn opj_stream_skip(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> i64 {
    assert!(p_size >= 0);
    if let Some(opj_skip) = p_stream.m_opj_skip {
        opj_skip(p_stream, p_size, p_event_mgr)
    } else {
        -1
    }
}

/// Original C function: `opj_stream_read_seek` (openjpeg/src/lib/openjp2/cio.c:600).
pub unsafe fn opj_stream_read_seek(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> bool {
    let _ = p_event_mgr;
    (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();
    (*p_stream).m_bytes_in_buffer = 0;

    let seek_ok = (*p_stream)
        .m_seek_fn
        .map(|seek_op| match seek_op {
            StreamSeekOp::Legacy(seek_fn) => seek_fn(p_size, (*p_stream).m_user_data),
        })
        .unwrap_or(false);
    if !seek_ok {
        (*p_stream).m_status.end = true;
        false
    } else {
        (*p_stream).m_status.end = false;
        (*p_stream).m_byte_offset = p_size;
        true
    }
}

/// Original C function: `opj_stream_write_seek` (openjpeg/src/lib/openjp2/cio.c:620).
pub unsafe fn opj_stream_write_seek(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> bool {
    if !opj_stream_flush(p_stream, p_event_mgr) {
        (*p_stream).m_status.error = true;
        return false;
    }

    (*p_stream).m_current_data = (*p_stream).m_stored_data.as_mut_ptr();
    (*p_stream).m_bytes_in_buffer = 0;

    let seek_ok = (*p_stream)
        .m_seek_fn
        .map(|seek_op| match seek_op {
            StreamSeekOp::Legacy(seek_fn) => seek_fn(p_size, (*p_stream).m_user_data),
        })
        .unwrap_or(false);
    if !seek_ok {
        (*p_stream).m_status.error = true;
        false
    } else {
        (*p_stream).m_byte_offset = p_size;
        true
    }
}

/// Original C function: `opj_stream_seek` (openjpeg/src/lib/openjp2/cio.c:641).
pub unsafe fn opj_stream_seek(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> bool {
    assert!(p_size >= 0);
    if let Some(opj_seek) = p_stream.m_opj_seek {
        opj_seek(p_stream, p_size, p_event_mgr)
    } else {
        false
    }
}

/// Original C function: `opj_stream_has_seek` (openjpeg/src/lib/openjp2/cio.c:648).
pub fn opj_stream_has_seek(p_stream: &Stream) -> bool {
    p_stream.m_seek_fn.is_some()
}
