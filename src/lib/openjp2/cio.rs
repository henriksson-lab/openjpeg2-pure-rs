use super::event;
use core::ffi::c_void;
use core::mem::size_of;

// Translation scaffold for OpenJPEG core module `cio`.

pub const OPJ_J2K_STREAM_CHUNK_SIZE: usize = 0x100000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamStatus {
    Unconfigured,
    Input(StreamInputStatus),
    Output(StreamOutputStatus),
}

impl Default for StreamStatus {
    fn default() -> Self {
        Self::Unconfigured
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StreamInputStatus {
    #[default]
    Active,
    End,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StreamOutputStatus {
    #[default]
    Active,
    Error,
}

pub type opj_stream_read_fn =
    unsafe fn(p_buffer: *mut c_void, p_nb_bytes: usize, p_user_data: *mut c_void) -> usize;
pub type opj_stream_write_fn =
    unsafe fn(p_buffer: *mut c_void, p_nb_bytes: usize, p_user_data: *mut c_void) -> usize;
pub type opj_stream_skip_fn = unsafe fn(p_nb_bytes: i64, p_user_data: *mut c_void) -> i64;
pub type opj_stream_seek_fn = unsafe fn(p_nb_bytes: i64, p_user_data: *mut c_void) -> bool;
pub type opj_stream_free_user_data_fn = unsafe fn(p_user_data: *mut c_void);
pub type opj_stream_skip_internal_fn = unsafe fn(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<StreamSkip, StreamError>;
pub type opj_stream_seek_internal_fn = unsafe fn(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<(), StreamError>;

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamError {
    End { completed: i64 },
    Error { completed: i64 },
    MissingCallback,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StreamSkip {
    pub bytes: i64,
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Some(free_user_data_fn) = self.m_free_user_data_fn {
            unsafe {
                // Safety: legacy stream owners install this callback for their own user-data
                // pointer; `Stream` calls it exactly once when the stream is dropped.
                free_user_data_fn(self.m_user_data);
            }
        }
    }
}

/// Original C function: `opj_write_bytes_BE` (openjpeg/src/lib/openjp2/cio.c:47).
pub fn opj_write_bytes_be_buf(p_buffer: &mut [u8], p_value: u32, p_nb_bytes: u32) {
    assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    assert!(p_buffer.len() >= p_nb_bytes as usize);
    let bytes = p_value.to_be_bytes();
    let start = size_of::<u32>() - p_nb_bytes as usize;
    p_buffer[..p_nb_bytes as usize].copy_from_slice(&bytes[start..]);
}

/// Original C function: `opj_write_bytes_LE` (openjpeg/src/lib/openjp2/cio.c:58).
pub fn opj_write_bytes_le_buf(p_buffer: &mut [u8], p_value: u32, p_nb_bytes: u32) {
    assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    assert!(p_buffer.len() >= p_nb_bytes as usize);
    let bytes = p_value.to_le_bytes();
    p_buffer[..p_nb_bytes as usize].copy_from_slice(&bytes[..p_nb_bytes as usize]);
}

/// Original C function: `opj_read_bytes_BE` (openjpeg/src/lib/openjp2/cio.c:71).
pub fn opj_read_bytes_be_buf(p_buffer: &[u8], p_nb_bytes: u32) -> u32 {
    assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    assert!(p_buffer.len() >= p_nb_bytes as usize);
    let mut bytes = [0u8; 4];
    let start = size_of::<u32>() - p_nb_bytes as usize;
    bytes[start..].copy_from_slice(&p_buffer[..p_nb_bytes as usize]);
    u32::from_be_bytes(bytes)
}

/// Original C function: `opj_read_bytes_LE` (openjpeg/src/lib/openjp2/cio.c:82).
pub fn opj_read_bytes_le_buf(p_buffer: &[u8], p_nb_bytes: u32) -> u32 {
    assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    assert!(p_buffer.len() >= p_nb_bytes as usize);
    let mut bytes = [0u8; 4];
    bytes[..p_nb_bytes as usize].copy_from_slice(&p_buffer[..p_nb_bytes as usize]);
    u32::from_le_bytes(bytes)
}

/// Original C function: `opj_write_double_BE` (openjpeg/src/lib/openjp2/cio.c:96).
pub fn opj_write_double_be(p_buffer: &mut [u8], p_value: f64) {
    assert!(p_buffer.len() >= size_of::<f64>());
    let bytes = p_value.to_be_bytes();
    p_buffer[..size_of::<f64>()].copy_from_slice(&bytes);
}

/// Original C function: `opj_write_double_LE` (openjpeg/src/lib/openjp2/cio.c:102).
pub fn opj_write_double_le(p_buffer: &mut [u8], p_value: f64) {
    assert!(p_buffer.len() >= size_of::<f64>());
    let bytes = p_value.to_le_bytes();
    p_buffer[..size_of::<f64>()].copy_from_slice(&bytes);
}

/// Original C function: `opj_read_double_BE` (openjpeg/src/lib/openjp2/cio.c:112).
pub fn opj_read_double_be(p_buffer: &[u8]) -> f64 {
    assert!(p_buffer.len() >= size_of::<f64>());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&p_buffer[..size_of::<f64>()]);
    f64::from_be_bytes(bytes)
}

/// Original C function: `opj_read_double_LE` (openjpeg/src/lib/openjp2/cio.c:118).
pub fn opj_read_double_le(p_buffer: &[u8]) -> f64 {
    assert!(p_buffer.len() >= size_of::<f64>());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&p_buffer[..size_of::<f64>()]);
    f64::from_le_bytes(bytes)
}

/// Original C function: `opj_write_float_BE` (openjpeg/src/lib/openjp2/cio.c:127).
pub fn opj_write_float_be(p_buffer: &mut [u8], p_value: f32) {
    assert!(p_buffer.len() >= size_of::<f32>());
    let bytes = p_value.to_be_bytes();
    p_buffer[..size_of::<f32>()].copy_from_slice(&bytes);
}

/// Original C function: `opj_write_float_LE` (openjpeg/src/lib/openjp2/cio.c:133).
pub fn opj_write_float_le(p_buffer: &mut [u8], p_value: f32) {
    assert!(p_buffer.len() >= size_of::<f32>());
    let bytes = p_value.to_le_bytes();
    p_buffer[..size_of::<f32>()].copy_from_slice(&bytes);
}

/// Original C function: `opj_read_float_BE` (openjpeg/src/lib/openjp2/cio.c:143).
pub fn opj_read_float_be(p_buffer: &[u8]) -> f32 {
    assert!(p_buffer.len() >= size_of::<f32>());
    let mut bytes = [0u8; 4];
    bytes.copy_from_slice(&p_buffer[..size_of::<f32>()]);
    f32::from_be_bytes(bytes)
}

/// Original C function: `opj_read_float_LE` (openjpeg/src/lib/openjp2/cio.c:149).
pub fn opj_read_float_le(p_buffer: &[u8]) -> f32 {
    assert!(p_buffer.len() >= size_of::<f32>());
    let mut bytes = [0u8; 4];
    bytes.copy_from_slice(&p_buffer[..size_of::<f32>()]);
    f32::from_le_bytes(bytes)
}

/// Original C function: `opj_stream_create` (openjpeg/src/lib/openjp2/cio.c:158).
pub fn opj_stream_create(p_buffer_size: usize, l_is_input: bool) -> Box<Stream> {
    let mut l_stream = Box::new(Stream::default());

    l_stream.m_buffer_size = p_buffer_size;
    l_stream.m_stored_data = vec![0; p_buffer_size];
    l_stream.m_current_data = l_stream.m_stored_data.as_mut_ptr();

    if l_is_input {
        l_stream.m_status = StreamStatus::Input(StreamInputStatus::Active);
        l_stream.m_opj_skip = Some(opj_stream_read_skip);
        l_stream.m_opj_seek = Some(opj_stream_read_seek);
    } else {
        l_stream.m_status = StreamStatus::Output(StreamOutputStatus::Active);
        l_stream.m_opj_skip = Some(opj_stream_write_skip);
        l_stream.m_opj_seek = Some(opj_stream_write_seek);
    }

    l_stream
}

/// Original C function: `opj_stream_default_create` (openjpeg/src/lib/openjp2/cio.c:191).
pub fn opj_stream_default_create(l_is_input: bool) -> Box<Stream> {
    opj_stream_create(OPJ_J2K_STREAM_CHUNK_SIZE, l_is_input)
}

/// Original C function: `opj_stream_set_read_function` (openjpeg/src/lib/openjp2/cio.c:213).
pub fn opj_stream_set_read_function(stream: &mut Stream, read_fn: Option<opj_stream_read_fn>) {
    if let StreamStatus::Input(_) = stream.m_status {
        stream.m_read_fn = read_fn.map(StreamReadOp::Legacy);
    }
}

/// Original C function: `opj_stream_set_seek_function` (openjpeg/src/lib/openjp2/cio.c:225).
pub fn opj_stream_set_seek_function(stream: &mut Stream, seek_fn: Option<opj_stream_seek_fn>) {
    stream.m_seek_fn = seek_fn.map(StreamSeekOp::Legacy);
}

/// Original C function: `opj_stream_set_write_function` (openjpeg/src/lib/openjp2/cio.c:236).
pub fn opj_stream_set_write_function(stream: &mut Stream, write_fn: Option<opj_stream_write_fn>) {
    if let StreamStatus::Output(_) = stream.m_status {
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
///
/// # Safety
///
/// `Stream::m_current_data` must point into `m_stored_data` or the caller-provided legacy buffer,
/// and any installed legacy callback must honor the OpenJPEG stream callback contract.
pub unsafe fn opj_stream_read_data(
    p_stream: &mut Stream,
    p_buffer: &mut [u8],
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<usize, StreamError> {
    let mut l_read_nb_bytes: usize = 0;
    let mut offset = 0usize;
    let mut p_size = p_buffer.len();
    if p_stream.m_bytes_in_buffer >= p_size {
        p_buffer[..p_size]
            .copy_from_slice(core::slice::from_raw_parts(p_stream.m_current_data, p_size));
        p_stream.m_current_data = p_stream.m_current_data.add(p_size);
        p_stream.m_bytes_in_buffer -= p_size;
        l_read_nb_bytes += p_size;
        p_stream.m_byte_offset += p_size as i64;
        return Ok(l_read_nb_bytes);
    }

    if p_stream.m_status == StreamStatus::Input(StreamInputStatus::End) {
        l_read_nb_bytes += p_stream.m_bytes_in_buffer;
        p_buffer[offset..offset + p_stream.m_bytes_in_buffer].copy_from_slice(
            core::slice::from_raw_parts(p_stream.m_current_data, p_stream.m_bytes_in_buffer),
        );
        p_stream.m_current_data = p_stream.m_current_data.add(p_stream.m_bytes_in_buffer);
        p_stream.m_byte_offset += p_stream.m_bytes_in_buffer as i64;
        p_stream.m_bytes_in_buffer = 0;
        return if l_read_nb_bytes == 0 {
            Err(StreamError::End { completed: 0 })
        } else {
            Ok(l_read_nb_bytes)
        };
    }

    if p_stream.m_bytes_in_buffer != 0 {
        l_read_nb_bytes += p_stream.m_bytes_in_buffer;
        p_buffer[offset..offset + p_stream.m_bytes_in_buffer].copy_from_slice(
            core::slice::from_raw_parts(p_stream.m_current_data, p_stream.m_bytes_in_buffer),
        );
        p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();
        offset += p_stream.m_bytes_in_buffer;
        p_size -= p_stream.m_bytes_in_buffer;
        p_stream.m_byte_offset += p_stream.m_bytes_in_buffer as i64;
        p_stream.m_bytes_in_buffer = 0;
    } else {
        p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();
    }

    loop {
        if p_size < p_stream.m_buffer_size {
            p_stream.m_bytes_in_buffer = if let Some(read_op) = p_stream.m_read_fn {
                match read_op {
                    StreamReadOp::Legacy(read_fn) => read_fn(
                        p_stream.m_stored_data.as_mut_ptr() as *mut c_void,
                        p_stream.m_buffer_size,
                        p_stream.m_user_data,
                    ),
                }
            } else {
                usize::MAX
            };

            if p_stream.m_bytes_in_buffer == usize::MAX {
                event::opj_event_msg(
                    p_event_mgr,
                    event::EventKind::Info,
                    c"Stream reached its end !\n",
                );

                p_stream.m_bytes_in_buffer = 0;
                p_stream.m_status = StreamStatus::Input(StreamInputStatus::End);
                return if l_read_nb_bytes == 0 {
                    Err(StreamError::End { completed: 0 })
                } else {
                    Ok(l_read_nb_bytes)
                };
            } else if p_stream.m_bytes_in_buffer < p_size {
                l_read_nb_bytes += p_stream.m_bytes_in_buffer;
                p_buffer[offset..offset + p_stream.m_bytes_in_buffer].copy_from_slice(
                    core::slice::from_raw_parts(
                        p_stream.m_current_data,
                        p_stream.m_bytes_in_buffer,
                    ),
                );
                p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();
                offset += p_stream.m_bytes_in_buffer;
                p_size -= p_stream.m_bytes_in_buffer;
                p_stream.m_byte_offset += p_stream.m_bytes_in_buffer as i64;
                p_stream.m_bytes_in_buffer = 0;
            } else {
                l_read_nb_bytes += p_size;
                p_buffer[offset..offset + p_size]
                    .copy_from_slice(core::slice::from_raw_parts(p_stream.m_current_data, p_size));
                p_stream.m_current_data = p_stream.m_current_data.add(p_size);
                p_stream.m_bytes_in_buffer -= p_size;
                p_stream.m_byte_offset += p_size as i64;
                return Ok(l_read_nb_bytes);
            }
        } else {
            p_stream.m_bytes_in_buffer = if let Some(read_op) = p_stream.m_read_fn {
                match read_op {
                    StreamReadOp::Legacy(read_fn) => read_fn(
                        p_buffer[offset..].as_mut_ptr() as *mut c_void,
                        p_size,
                        p_stream.m_user_data,
                    ),
                }
            } else {
                usize::MAX
            };

            if p_stream.m_bytes_in_buffer == usize::MAX {
                event::opj_event_msg(
                    p_event_mgr,
                    event::EventKind::Info,
                    c"Stream reached its end !\n",
                );

                p_stream.m_bytes_in_buffer = 0;
                p_stream.m_status = StreamStatus::Input(StreamInputStatus::End);
                return if l_read_nb_bytes == 0 {
                    Err(StreamError::End { completed: 0 })
                } else {
                    Ok(l_read_nb_bytes)
                };
            } else if p_stream.m_bytes_in_buffer < p_size {
                l_read_nb_bytes += p_stream.m_bytes_in_buffer;
                p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();
                offset += p_stream.m_bytes_in_buffer;
                p_size -= p_stream.m_bytes_in_buffer;
                p_stream.m_byte_offset += p_stream.m_bytes_in_buffer as i64;
                p_stream.m_bytes_in_buffer = 0;
            } else {
                l_read_nb_bytes += p_stream.m_bytes_in_buffer;
                p_stream.m_byte_offset += p_stream.m_bytes_in_buffer as i64;
                p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();
                p_stream.m_bytes_in_buffer = 0;
                return Ok(l_read_nb_bytes);
            }
        }
    }
}

/// Original C function: `opj_stream_write_data` (openjpeg/src/lib/openjp2/cio.c:385).
///
/// # Safety
///
/// `Stream::m_current_data` must point into the owned stream buffer, and any installed legacy
/// callback must honor the OpenJPEG stream callback contract.
pub unsafe fn opj_stream_write_data(
    p_stream: &mut Stream,
    p_buffer: &[u8],
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<usize, StreamError> {
    let mut l_write_nb_bytes: usize = 0;
    let mut offset = 0usize;
    let mut p_size = p_buffer.len();

    if p_stream.m_status == StreamStatus::Output(StreamOutputStatus::Error) {
        return Err(StreamError::Error { completed: 0 });
    }

    loop {
        let l_remaining_bytes = p_stream.m_buffer_size - p_stream.m_bytes_in_buffer;

        if l_remaining_bytes >= p_size {
            core::slice::from_raw_parts_mut(p_stream.m_current_data, p_size)
                .copy_from_slice(&p_buffer[offset..offset + p_size]);

            p_stream.m_current_data = p_stream.m_current_data.add(p_size);
            p_stream.m_bytes_in_buffer += p_size;
            l_write_nb_bytes += p_size;
            p_stream.m_byte_offset += p_size as i64;

            return Ok(l_write_nb_bytes);
        }

        if l_remaining_bytes != 0 {
            l_write_nb_bytes += l_remaining_bytes;

            core::slice::from_raw_parts_mut(p_stream.m_current_data, l_remaining_bytes)
                .copy_from_slice(&p_buffer[offset..offset + l_remaining_bytes]);

            p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();

            offset += l_remaining_bytes;
            p_size -= l_remaining_bytes;
            p_stream.m_bytes_in_buffer += l_remaining_bytes;
            p_stream.m_byte_offset += l_remaining_bytes as i64;
        }

        if opj_stream_flush(p_stream, p_event_mgr).is_err() {
            return Err(StreamError::Error {
                completed: l_write_nb_bytes as i64,
            });
        }
    }
}

/// Original C function: `opj_stream_flush` (openjpeg/src/lib/openjp2/cio.c:433).
///
/// # Safety
///
/// `Stream::m_current_data` must point into the owned stream buffer, and any installed legacy
/// write callback must honor the OpenJPEG stream callback contract.
pub unsafe fn opj_stream_flush(
    p_stream: &mut Stream,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<(), StreamError> {
    p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();

    while p_stream.m_bytes_in_buffer != 0 {
        let l_current_write_nb_bytes = if let Some(write_op) = p_stream.m_write_fn {
            match write_op {
                StreamWriteOp::Legacy(write_fn) => write_fn(
                    p_stream.m_current_data as *mut c_void,
                    p_stream.m_bytes_in_buffer,
                    p_stream.m_user_data,
                ),
            }
        } else {
            usize::MAX
        };

        if l_current_write_nb_bytes == usize::MAX {
            p_stream.m_status = StreamStatus::Output(StreamOutputStatus::Error);
            event::opj_event_msg(
                p_event_mgr,
                event::EventKind::Info,
                c"Error on writing stream!\n",
            );

            return Err(StreamError::Error { completed: 0 });
        }

        p_stream.m_current_data = p_stream.m_current_data.add(l_current_write_nb_bytes);
        p_stream.m_bytes_in_buffer -= l_current_write_nb_bytes;
    }

    p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();

    Ok(())
}

/// Original C function: `opj_stream_read_skip` (openjpeg/src/lib/openjp2/cio.c:463).
///
/// # Safety
///
/// `Stream::m_current_data` must point into the owned stream buffer, and any installed legacy
/// skip/seek callback must honor the OpenJPEG stream callback contract.
pub unsafe fn opj_stream_read_skip(
    p_stream: &mut Stream,
    mut p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<StreamSkip, StreamError> {
    let mut l_skip_nb_bytes: i64 = 0;

    assert!(p_size >= 0);

    if p_stream.m_bytes_in_buffer >= p_size as usize {
        p_stream.m_current_data = p_stream.m_current_data.add(p_size as usize);
        p_stream.m_bytes_in_buffer -= p_size as usize;
        l_skip_nb_bytes += p_size;
        p_stream.m_byte_offset += l_skip_nb_bytes;
        return Ok(StreamSkip {
            bytes: l_skip_nb_bytes,
        });
    }

    if p_stream.m_status == StreamStatus::Input(StreamInputStatus::End) {
        l_skip_nb_bytes += p_stream.m_bytes_in_buffer as i64;
        p_stream.m_current_data = p_stream.m_current_data.add(p_stream.m_bytes_in_buffer);
        p_stream.m_bytes_in_buffer = 0;
        p_stream.m_byte_offset += l_skip_nb_bytes;
        return if l_skip_nb_bytes == 0 {
            Err(StreamError::End { completed: 0 })
        } else {
            Ok(StreamSkip {
                bytes: l_skip_nb_bytes,
            })
        };
    }

    if p_stream.m_bytes_in_buffer != 0 {
        l_skip_nb_bytes += p_stream.m_bytes_in_buffer as i64;
        p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();
        p_size -= p_stream.m_bytes_in_buffer as i64;
        p_stream.m_bytes_in_buffer = 0;
    }

    while p_size > 0 {
        if (p_stream.m_byte_offset + l_skip_nb_bytes + p_size) as u64 > p_stream.m_user_data_length
        {
            event::opj_event_msg(
                p_event_mgr,
                event::EventKind::Info,
                c"Stream reached its end !\n",
            );

            p_stream.m_byte_offset += l_skip_nb_bytes;
            l_skip_nb_bytes = (p_stream.m_user_data_length - p_stream.m_byte_offset as u64) as i64;

            let _ = opj_stream_read_seek(p_stream, p_stream.m_user_data_length as i64, p_event_mgr);
            p_stream.m_status = StreamStatus::Input(StreamInputStatus::End);

            return if l_skip_nb_bytes == 0 {
                Err(StreamError::End { completed: 0 })
            } else {
                Err(StreamError::End {
                    completed: l_skip_nb_bytes,
                })
            };
        }

        let l_current_skip_nb_bytes = if let Some(skip_op) = p_stream.m_skip_fn {
            match skip_op {
                StreamSkipOp::Legacy(skip_fn) => skip_fn(p_size, p_stream.m_user_data),
            }
        } else {
            -1
        };
        if l_current_skip_nb_bytes == -1 {
            event::opj_event_msg(
                p_event_mgr,
                event::EventKind::Info,
                c"Stream reached its end !\n",
            );

            p_stream.m_status = StreamStatus::Input(StreamInputStatus::End);
            p_stream.m_byte_offset += l_skip_nb_bytes;
            return if l_skip_nb_bytes == 0 {
                Err(StreamError::End { completed: 0 })
            } else {
                Err(StreamError::End {
                    completed: l_skip_nb_bytes,
                })
            };
        }
        p_size -= l_current_skip_nb_bytes;
        l_skip_nb_bytes += l_current_skip_nb_bytes;
    }

    p_stream.m_byte_offset += l_skip_nb_bytes;

    Ok(StreamSkip {
        bytes: l_skip_nb_bytes,
    })
}

/// Original C function: `opj_stream_write_skip` (openjpeg/src/lib/openjp2/cio.c:538).
///
/// # Safety
///
/// `Stream::m_current_data` must point into the owned stream buffer, and any installed legacy
/// skip/write callback must honor the OpenJPEG stream callback contract.
pub unsafe fn opj_stream_write_skip(
    p_stream: &mut Stream,
    mut p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<StreamSkip, StreamError> {
    let mut l_skip_nb_bytes: i64 = 0;

    if p_stream.m_status == StreamStatus::Output(StreamOutputStatus::Error) {
        return Err(StreamError::Error { completed: 0 });
    }

    if opj_stream_flush(p_stream, p_event_mgr).is_err() {
        p_stream.m_status = StreamStatus::Output(StreamOutputStatus::Error);
        p_stream.m_bytes_in_buffer = 0;
        return Err(StreamError::Error { completed: 0 });
    }

    while p_size > 0 {
        let l_current_skip_nb_bytes = if let Some(skip_op) = p_stream.m_skip_fn {
            match skip_op {
                StreamSkipOp::Legacy(skip_fn) => skip_fn(p_size, p_stream.m_user_data),
            }
        } else {
            -1
        };

        if l_current_skip_nb_bytes == -1 {
            event::opj_event_msg(p_event_mgr, event::EventKind::Info, c"Stream error!\n");

            p_stream.m_status = StreamStatus::Output(StreamOutputStatus::Error);
            p_stream.m_byte_offset += l_skip_nb_bytes;
            return if l_skip_nb_bytes == 0 {
                Err(StreamError::Error { completed: 0 })
            } else {
                Err(StreamError::Error {
                    completed: l_skip_nb_bytes,
                })
            };
        }
        p_size -= l_current_skip_nb_bytes;
        l_skip_nb_bytes += l_current_skip_nb_bytes;
    }

    p_stream.m_byte_offset += l_skip_nb_bytes;

    Ok(StreamSkip {
        bytes: l_skip_nb_bytes,
    })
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
///
/// # Safety
///
/// Dispatches to the configured legacy skip callback, which must honor the OpenJPEG stream
/// callback contract.
pub unsafe fn opj_stream_skip(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<StreamSkip, StreamError> {
    assert!(p_size >= 0);
    if let Some(opj_skip) = p_stream.m_opj_skip {
        opj_skip(p_stream, p_size, p_event_mgr)
    } else {
        Err(StreamError::MissingCallback)
    }
}

/// Original C function: `opj_stream_read_seek` (openjpeg/src/lib/openjp2/cio.c:600).
///
/// # Safety
///
/// Any installed legacy seek callback must honor the OpenJPEG stream callback contract.
pub unsafe fn opj_stream_read_seek(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<(), StreamError> {
    let _ = p_event_mgr;
    p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();
    p_stream.m_bytes_in_buffer = 0;

    let seek_ok = p_stream
        .m_seek_fn
        .map(|seek_op| match seek_op {
            StreamSeekOp::Legacy(seek_fn) => seek_fn(p_size, p_stream.m_user_data),
        })
        .unwrap_or(false);
    if !seek_ok {
        p_stream.m_status = StreamStatus::Input(StreamInputStatus::End);
        Err(StreamError::End { completed: 0 })
    } else {
        p_stream.m_status = StreamStatus::Input(StreamInputStatus::Active);
        p_stream.m_byte_offset = p_size;
        Ok(())
    }
}

/// Original C function: `opj_stream_write_seek` (openjpeg/src/lib/openjp2/cio.c:620).
///
/// # Safety
///
/// `Stream::m_current_data` must point into the owned stream buffer, and any installed legacy
/// seek/write callback must honor the OpenJPEG stream callback contract.
pub unsafe fn opj_stream_write_seek(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<(), StreamError> {
    if opj_stream_flush(p_stream, p_event_mgr).is_err() {
        p_stream.m_status = StreamStatus::Output(StreamOutputStatus::Error);
        return Err(StreamError::Error { completed: 0 });
    }

    p_stream.m_current_data = p_stream.m_stored_data.as_mut_ptr();
    p_stream.m_bytes_in_buffer = 0;

    let seek_ok = p_stream
        .m_seek_fn
        .map(|seek_op| match seek_op {
            StreamSeekOp::Legacy(seek_fn) => seek_fn(p_size, p_stream.m_user_data),
        })
        .unwrap_or(false);
    if !seek_ok {
        p_stream.m_status = StreamStatus::Output(StreamOutputStatus::Error);
        Err(StreamError::Error { completed: 0 })
    } else {
        p_stream.m_byte_offset = p_size;
        Ok(())
    }
}

/// Original C function: `opj_stream_seek` (openjpeg/src/lib/openjp2/cio.c:641).
///
/// # Safety
///
/// Dispatches to the configured legacy seek callback, which must honor the OpenJPEG stream
/// callback contract.
pub unsafe fn opj_stream_seek(
    p_stream: &mut Stream,
    p_size: i64,
    p_event_mgr: *mut event::opj_event_mgr,
) -> Result<(), StreamError> {
    assert!(p_size >= 0);
    if let Some(opj_seek) = p_stream.m_opj_seek {
        opj_seek(p_stream, p_size, p_event_mgr)
    } else {
        Err(StreamError::MissingCallback)
    }
}

/// Original C function: `opj_stream_has_seek` (openjpeg/src/lib/openjp2/cio.c:648).
pub fn opj_stream_has_seek(p_stream: &Stream) -> bool {
    p_stream.m_seek_fn.is_some()
}
