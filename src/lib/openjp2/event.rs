//! Event/message reporting (`EventReporter`) for errors, warnings, and info.
//!
//! Translated from the OpenJPEG core module `event`.

use core::ffi::CStr;

// Translation scaffold for OpenJPEG core module `event`.

/// Diagnostic category emitted by codec parsing, encoding, and container logic.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventKind {
    Error,
    Warning,
    Info,
}

/// Sink for codec diagnostics.
pub trait EventReporter {
    fn emit(&mut self, event_type: EventKind, msg: &CStr);
}

/// Event reporter used by transitional call paths that still omit diagnostics.
#[derive(Debug, Default)]
pub struct NoopEventReporter;

impl EventReporter for NoopEventReporter {
    fn emit(&mut self, _event_type: EventKind, _msg: &CStr) {}
}

/// Event reporter backed by one Rust callback that receives the event kind.
pub struct CallbackEventReporter<F>
where
    F: FnMut(EventKind, &str),
{
    pub callback: F,
}

impl<F> EventReporter for CallbackEventReporter<F>
where
    F: FnMut(EventKind, &str),
{
    fn emit(&mut self, event_type: EventKind, msg: &CStr) {
        let message = msg.to_string_lossy();
        (self.callback)(event_type, message.as_ref());
    }
}

/// Original C function: `opj_default_callback` (openjpeg/src/lib/openjp2/event.c:81).
pub fn opj_default_callback(_event_type: EventKind, _msg: &str) {}
