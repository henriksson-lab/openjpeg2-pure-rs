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
    ///
    /// `std::io::Seek` allows positioning *past* the end of a stream (e.g. a
    /// `Cursor` after skipping a box whose declared length exceeds the data),
    /// so the difference saturates at 0 instead of underflowing: a wrapped
    /// value would make every "enough bytes left?" check pass and let a
    /// header-declared size drive a huge allocation.
    fn remaining(&mut self) -> std::io::Result<u64> {
        let cur = self.stream_position()?;
        let end = self.seek(SeekFrom::End(0))?;
        self.seek(SeekFrom::Start(cur))?;
        Ok(end.saturating_sub(cur))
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
    debug_assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    debug_assert!(p_buffer.len() >= p_nb_bytes as usize);
    let bytes = p_value.to_be_bytes();
    let start = size_of::<u32>() - p_nb_bytes as usize;
    p_buffer[..p_nb_bytes as usize].copy_from_slice(&bytes[start..]);
}

/// Original C function: `opj_read_bytes_BE` (openjpeg/src/lib/openjp2/cio.c:71).
pub fn opj_read_bytes_be_buf(p_buffer: &[u8], p_nb_bytes: u32) -> u32 {
    debug_assert!(p_nb_bytes > 0 && (p_nb_bytes as usize) <= size_of::<u32>());
    debug_assert!(p_buffer.len() >= p_nb_bytes as usize);
    let mut bytes = [0u8; 4];
    let start = size_of::<u32>() - p_nb_bytes as usize;
    bytes[start..].copy_from_slice(&p_buffer[..p_nb_bytes as usize]);
    u32::from_be_bytes(bytes)
}
