//! Codec byte streams (`CodecStream`) over memory and files.
//!
//! `CodecStream` is a thin supertrait over [`std::io`]'s `Read + Write + Seek`,
//! blanket-implemented for every seekable read/write handle. In-memory streams
//! use [`std::io::Cursor`]; file streams use [`std::fs::File`]. Only the
//! `remaining` convenience (bytes from the current position to end-of-stream)
//! is added on top.

use core::mem::size_of;
use std::io::{Read, Seek, SeekFrom, Write};

/// JPEG 2000 byte stream used by codestream and JP2 container readers/writers.
///
/// This is a thin supertrait over the standard `std::io` stream traits; it is
/// blanket-implemented for any `Read + Write + Seek` type (e.g.
/// [`std::io::Cursor`] and [`std::fs::File`]), so codec functions can keep
/// taking `&mut dyn cio::CodecStream`.
pub trait CodecStream: Read + Write + Seek {
    /// Bytes from the current position to end-of-stream.
    fn remaining(&mut self) -> std::io::Result<u64> {
        let cur = self.stream_position()?;
        let end = self.seek(SeekFrom::End(0))?;
        self.seek(SeekFrom::Start(cur))?;
        Ok(end - cur)
    }
}

impl<T: Read + Write + Seek + ?Sized> CodecStream for T {}

/// Reads into `buf` until it is full or end-of-stream is reached, returning the
/// number of bytes actually read.
///
/// Unlike [`Read::read_exact`], a short count is *not* an error: it signals that
/// the stream ended early (used by the decoder for the final, possibly
/// truncated, tile-part where a partial read moves the codec into its
/// end-of-codestream state).
pub fn read_available(stream: &mut dyn CodecStream, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut total = 0;
    while total < buf.len() {
        match stream.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(total)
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
