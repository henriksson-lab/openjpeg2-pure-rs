//! Codec byte streams (`CodecStream`) over memory and files.
//!
//! Translated from the OpenJPEG core module `cio`.

use super::event;
use core::mem::size_of;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

// Translation scaffold for OpenJPEG core module `cio`.

pub const OPJ_J2K_STREAM_CHUNK_SIZE: usize = 0x100000;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
/// Read-side stream state.
pub enum StreamInputStatus {
    #[default]
    Active,
    End,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
/// Write-side stream state.
pub enum StreamOutputStatus {
    #[default]
    Active,
    Error,
}

/// JPEG 2000 byte stream used by codestream and JP2 container readers/writers.
pub trait CodecStream {
    fn read(
        &mut self,
        buffer: &mut [u8],
        events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError>;
    fn write(
        &mut self,
        buffer: &[u8],
        events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError>;
    fn flush(&mut self, events: &mut dyn event::EventReporter) -> Result<(), StreamError>;
    fn skip(
        &mut self,
        byte_count: i64,
        events: &mut dyn event::EventReporter,
    ) -> Result<StreamSkip, StreamError>;
    fn seek(
        &mut self,
        byte_offset: i64,
        events: &mut dyn event::EventReporter,
    ) -> Result<(), StreamError>;
    fn tell(&self) -> i64;
    fn remaining(&self) -> i64;
    fn has_seek(&self) -> bool;
}

/// Owned byte source for input streams backed by memory.
#[derive(Debug, Default)]
pub struct MemoryInputStream {
    data: Vec<u8>,
    pos: usize,
    byte_offset: i64,
    status: StreamInputStatus,
}

/// Owned byte sink for output streams backed by memory.
#[derive(Debug, Default)]
pub struct MemoryOutputStream {
    data: Vec<u8>,
    pos: usize,
    buffered: Vec<u8>,
    byte_offset: i64,
    status: StreamOutputStatus,
}

/// Seekable JPEG 2000 input stream backed by an owned file handle.
#[derive(Debug)]
pub struct FileInputStream {
    file: File,
    len: u64,
    byte_offset: i64,
    status: StreamInputStatus,
}

/// Seekable JPEG 2000 output stream backed by an owned file handle.
#[derive(Debug)]
pub struct FileOutputStream {
    file: File,
    byte_offset: i64,
    status: StreamOutputStatus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Stream read/write/skip failure with the number of bytes completed.
pub enum StreamError {
    End { completed: i64 },
    Error { completed: i64 },
}

/// Result of a successful stream skip operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StreamSkip {
    pub bytes: i64,
}

impl MemoryInputStream {
    /// Creates a seekable input stream over owned bytes.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            byte_offset: 0,
            status: StreamInputStatus::Active,
        }
    }
}

impl CodecStream for MemoryInputStream {
    fn read(
        &mut self,
        buffer: &mut [u8],
        events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError> {
        if self.status == StreamInputStatus::End {
            return Err(StreamError::End { completed: 0 });
        }

        let available = self.data.len().saturating_sub(self.pos);
        let count = available.min(buffer.len());
        if count == 0 {
            self.status = StreamInputStatus::End;
            events.emit(event::EventKind::Info, c"Stream reached its end !\n");
            return Err(StreamError::End { completed: 0 });
        }

        buffer[..count].copy_from_slice(&self.data[self.pos..self.pos + count]);
        self.pos += count;
        self.byte_offset += count as i64;

        if count < buffer.len() {
            self.status = StreamInputStatus::End;
            events.emit(event::EventKind::Info, c"Stream reached its end !\n");
        }

        Ok(count)
    }

    fn write(
        &mut self,
        _buffer: &[u8],
        _events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError> {
        Err(StreamError::Error { completed: 0 })
    }

    fn flush(&mut self, _events: &mut dyn event::EventReporter) -> Result<(), StreamError> {
        Ok(())
    }

    fn skip(
        &mut self,
        byte_count: i64,
        events: &mut dyn event::EventReporter,
    ) -> Result<StreamSkip, StreamError> {
        assert!(byte_count >= 0);

        if self.status == StreamInputStatus::End {
            return Err(StreamError::End { completed: 0 });
        }

        let available = self.data.len().saturating_sub(self.pos) as i64;
        let count = available.min(byte_count);
        self.pos += count as usize;
        self.byte_offset += count;

        if count < byte_count {
            self.status = StreamInputStatus::End;
            events.emit(event::EventKind::Info, c"Stream reached its end !\n");
            if count == 0 {
                Err(StreamError::End { completed: 0 })
            } else {
                Err(StreamError::End { completed: count })
            }
        } else {
            Ok(StreamSkip { bytes: count })
        }
    }

    fn seek(
        &mut self,
        byte_offset: i64,
        _events: &mut dyn event::EventReporter,
    ) -> Result<(), StreamError> {
        if byte_offset < 0 || byte_offset as usize > self.data.len() {
            self.status = StreamInputStatus::End;
            Err(StreamError::End { completed: 0 })
        } else {
            self.pos = byte_offset as usize;
            self.byte_offset = byte_offset;
            self.status = StreamInputStatus::Active;
            Ok(())
        }
    }

    fn tell(&self) -> i64 {
        self.byte_offset
    }

    fn remaining(&self) -> i64 {
        (self.data.len() as i64).saturating_sub(self.byte_offset)
    }

    fn has_seek(&self) -> bool {
        true
    }
}

impl FileInputStream {
    /// Opens a seekable input stream from a filesystem path.
    pub fn from_path(path: impl AsRef<Path>) -> std::io::Result<Self> {
        Self::from_file(File::open(path)?)
    }

    /// Creates a seekable input stream from an already-open file.
    pub fn from_file(file: File) -> std::io::Result<Self> {
        let len = file.metadata()?.len();
        Ok(Self {
            file,
            len,
            byte_offset: 0,
            status: StreamInputStatus::Active,
        })
    }
}

impl CodecStream for FileInputStream {
    fn read(
        &mut self,
        buffer: &mut [u8],
        events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError> {
        if self.status == StreamInputStatus::End {
            return Err(StreamError::End { completed: 0 });
        }

        match self.file.read(buffer) {
            Ok(0) => {
                self.status = StreamInputStatus::End;
                events.emit(event::EventKind::Info, c"Stream reached its end !\n");
                Err(StreamError::End { completed: 0 })
            }
            Ok(count) => {
                self.byte_offset += count as i64;
                if count < buffer.len() {
                    self.status = StreamInputStatus::End;
                    events.emit(event::EventKind::Info, c"Stream reached its end !\n");
                }
                Ok(count)
            }
            Err(_) => {
                self.status = StreamInputStatus::End;
                events.emit(event::EventKind::Info, c"Stream reached its end !\n");
                Err(StreamError::End { completed: 0 })
            }
        }
    }

    fn write(
        &mut self,
        _buffer: &[u8],
        _events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError> {
        Err(StreamError::Error { completed: 0 })
    }

    fn flush(&mut self, _events: &mut dyn event::EventReporter) -> Result<(), StreamError> {
        Ok(())
    }

    fn skip(
        &mut self,
        byte_count: i64,
        events: &mut dyn event::EventReporter,
    ) -> Result<StreamSkip, StreamError> {
        assert!(byte_count >= 0);

        if self.status == StreamInputStatus::End {
            return Err(StreamError::End { completed: 0 });
        }

        let remaining = self.len.saturating_sub(self.byte_offset as u64) as i64;
        let count = remaining.min(byte_count);
        let target = self.byte_offset + count;
        if self.file.seek(SeekFrom::Start(target as u64)).is_err() {
            self.status = StreamInputStatus::End;
            events.emit(event::EventKind::Info, c"Stream reached its end !\n");
            return Err(StreamError::End { completed: 0 });
        }
        self.byte_offset = target;

        if count < byte_count {
            self.status = StreamInputStatus::End;
            events.emit(event::EventKind::Info, c"Stream reached its end !\n");
            if count == 0 {
                Err(StreamError::End { completed: 0 })
            } else {
                Err(StreamError::End { completed: count })
            }
        } else {
            Ok(StreamSkip { bytes: count })
        }
    }

    fn seek(
        &mut self,
        byte_offset: i64,
        _events: &mut dyn event::EventReporter,
    ) -> Result<(), StreamError> {
        if byte_offset < 0 || byte_offset as u64 > self.len {
            self.status = StreamInputStatus::End;
            return Err(StreamError::End { completed: 0 });
        }

        if self.file.seek(SeekFrom::Start(byte_offset as u64)).is_err() {
            self.status = StreamInputStatus::End;
            Err(StreamError::End { completed: 0 })
        } else {
            self.byte_offset = byte_offset;
            self.status = StreamInputStatus::Active;
            Ok(())
        }
    }

    fn tell(&self) -> i64 {
        self.byte_offset
    }

    fn remaining(&self) -> i64 {
        (self.len as i64).saturating_sub(self.byte_offset)
    }

    fn has_seek(&self) -> bool {
        true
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

impl MemoryOutputStream {
    /// Creates a seekable output stream with an internal staging buffer.
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            pos: 0,
            buffered: Vec::with_capacity(OPJ_J2K_STREAM_CHUNK_SIZE),
            byte_offset: 0,
            status: StreamOutputStatus::Active,
        }
    }

    /// Returns the encoded bytes after flushing any pending buffered output.
    pub fn into_inner(
        mut self,
        events: &mut dyn event::EventReporter,
    ) -> Result<Vec<u8>, StreamError> {
        self.flush(events)?;
        Ok(self.data)
    }
}

impl CodecStream for MemoryOutputStream {
    fn read(
        &mut self,
        _buffer: &mut [u8],
        _events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError> {
        Err(StreamError::End { completed: 0 })
    }

    fn write(
        &mut self,
        buffer: &[u8],
        events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError> {
        if self.status == StreamOutputStatus::Error {
            return Err(StreamError::Error { completed: 0 });
        }

        let mut offset = 0usize;
        while offset < buffer.len() {
            let remaining = OPJ_J2K_STREAM_CHUNK_SIZE - self.buffered.len();
            if remaining == 0 {
                self.flush(events)?;
                continue;
            }

            let count = remaining.min(buffer.len() - offset);
            self.buffered
                .extend_from_slice(&buffer[offset..offset + count]);
            self.byte_offset += count as i64;
            offset += count;
        }

        Ok(buffer.len())
    }

    fn flush(&mut self, _events: &mut dyn event::EventReporter) -> Result<(), StreamError> {
        if self.status == StreamOutputStatus::Error {
            return Err(StreamError::Error { completed: 0 });
        }

        if !self.buffered.is_empty() {
            let end = self.pos + self.buffered.len();
            if end > self.data.len() {
                self.data.resize(end, 0);
            }
            self.data[self.pos..end].copy_from_slice(&self.buffered);
            self.pos = end;
            self.buffered.clear();
        }

        Ok(())
    }

    fn skip(
        &mut self,
        byte_count: i64,
        events: &mut dyn event::EventReporter,
    ) -> Result<StreamSkip, StreamError> {
        assert!(byte_count >= 0);
        if self.status == StreamOutputStatus::Error {
            return Err(StreamError::Error { completed: 0 });
        }

        self.flush(events)?;
        let new_pos = self.pos.saturating_add(byte_count as usize);
        if new_pos > self.data.len() {
            self.data.resize(new_pos, 0);
        }
        self.pos = new_pos;
        self.byte_offset += byte_count;
        Ok(StreamSkip { bytes: byte_count })
    }

    fn seek(
        &mut self,
        byte_offset: i64,
        events: &mut dyn event::EventReporter,
    ) -> Result<(), StreamError> {
        if byte_offset < 0 {
            self.status = StreamOutputStatus::Error;
            return Err(StreamError::Error { completed: 0 });
        }

        self.flush(events)?;
        let pos = byte_offset as usize;
        if pos > self.data.len() {
            self.data.resize(pos, 0);
        }
        self.pos = pos;
        self.byte_offset = byte_offset;
        Ok(())
    }

    fn tell(&self) -> i64 {
        self.byte_offset
    }

    fn remaining(&self) -> i64 {
        (self.data.len() as i64).saturating_sub(self.byte_offset)
    }

    fn has_seek(&self) -> bool {
        true
    }
}

impl FileOutputStream {
    /// Creates or truncates a seekable output stream at a filesystem path.
    pub fn from_path(path: impl AsRef<Path>) -> std::io::Result<Self> {
        Ok(Self::from_file(File::create(path)?))
    }

    /// Creates a seekable output stream from an already-open file.
    pub fn from_file(file: File) -> Self {
        Self {
            file,
            byte_offset: 0,
            status: StreamOutputStatus::Active,
        }
    }

    /// Flushes pending output and returns the owned file handle.
    pub fn into_inner(
        mut self,
        events: &mut dyn event::EventReporter,
    ) -> Result<File, StreamError> {
        self.flush(events)?;
        Ok(self.file)
    }
}

impl CodecStream for FileOutputStream {
    fn read(
        &mut self,
        _buffer: &mut [u8],
        _events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError> {
        Err(StreamError::End { completed: 0 })
    }

    fn write(
        &mut self,
        buffer: &[u8],
        events: &mut dyn event::EventReporter,
    ) -> Result<usize, StreamError> {
        if self.status == StreamOutputStatus::Error {
            return Err(StreamError::Error { completed: 0 });
        }

        match self.file.write(buffer) {
            Ok(count) => {
                self.byte_offset += count as i64;
                Ok(count)
            }
            Err(_) => {
                self.status = StreamOutputStatus::Error;
                events.emit(event::EventKind::Info, c"Stream error!\n");
                Err(StreamError::Error { completed: 0 })
            }
        }
    }

    fn flush(&mut self, events: &mut dyn event::EventReporter) -> Result<(), StreamError> {
        if self.status == StreamOutputStatus::Error {
            return Err(StreamError::Error { completed: 0 });
        }

        if self.file.flush().is_err() {
            self.status = StreamOutputStatus::Error;
            events.emit(event::EventKind::Info, c"Error on writing stream!\n");
            Err(StreamError::Error { completed: 0 })
        } else {
            Ok(())
        }
    }

    fn skip(
        &mut self,
        byte_count: i64,
        events: &mut dyn event::EventReporter,
    ) -> Result<StreamSkip, StreamError> {
        assert!(byte_count >= 0);
        let target = self.byte_offset + byte_count;
        self.seek(target, events)?;
        Ok(StreamSkip { bytes: byte_count })
    }

    fn seek(
        &mut self,
        byte_offset: i64,
        events: &mut dyn event::EventReporter,
    ) -> Result<(), StreamError> {
        if byte_offset < 0 || self.status == StreamOutputStatus::Error {
            self.status = StreamOutputStatus::Error;
            return Err(StreamError::Error { completed: 0 });
        }

        if self.file.seek(SeekFrom::Start(byte_offset as u64)).is_err() {
            self.status = StreamOutputStatus::Error;
            events.emit(event::EventKind::Info, c"Stream error!\n");
            Err(StreamError::Error { completed: 0 })
        } else {
            self.byte_offset = byte_offset;
            Ok(())
        }
    }

    fn tell(&self) -> i64 {
        self.byte_offset
    }

    fn remaining(&self) -> i64 {
        0
    }

    fn has_seek(&self) -> bool {
        true
    }
}
