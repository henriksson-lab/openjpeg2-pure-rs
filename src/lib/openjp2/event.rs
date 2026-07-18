use core::ffi::CStr;
use core::fmt;

// Translation scaffold for OpenJPEG core module `event`.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventKind {
    Error,
    Warning,
    Info,
}

pub enum EventHandler {
    Rust(Box<dyn FnMut(&str)>),
}

impl fmt::Debug for EventHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rust(_) => f.write_str("EventHandler::Rust(..)"),
        }
    }
}

#[derive(Debug, Default)]
pub struct EventManager {
    pub error: Option<EventHandler>,
    pub warning: Option<EventHandler>,
    pub info: Option<EventHandler>,
}

#[allow(non_camel_case_types)]
pub type opj_event_mgr = EventManager;

impl EventManager {
    pub fn set_rust_handler<F>(&mut self, event_type: EventKind, handler: F)
    where
        F: FnMut(&str) + 'static,
    {
        self.set_handler(event_type, Some(EventHandler::Rust(Box::new(handler))));
    }

    pub fn set_handler(&mut self, event_type: EventKind, handler: Option<EventHandler>) {
        match event_type {
            EventKind::Error => self.error = handler,
            EventKind::Warning => self.warning = handler,
            EventKind::Info => self.info = handler,
        }
    }

    pub fn emit_cstr(&mut self, event_type: EventKind, msg: &CStr) {
        let handler = match event_type {
            EventKind::Error => self.error.as_mut(),
            EventKind::Warning => self.warning.as_mut(),
            EventKind::Info => self.info.as_mut(),
        };

        if let Some(EventHandler::Rust(handler)) = handler {
            let message = msg.to_string_lossy();
            handler(message.as_ref());
        }
    }
}

/// Original C function: `opj_default_callback` (openjpeg/src/lib/openjp2/event.c:81).
pub fn opj_default_callback(_msg: &str) {}

/// Original C function: `opj_event_msg` (openjpeg/src/lib/openjp2/event.c:91).
///
/// # Safety
///
/// `p_event_mgr` must be null or point to a valid `EventManager`.
pub unsafe fn opj_event_msg(p_event_mgr: *mut EventManager, event_type: EventKind, msg: &CStr) {
    if let Some(p_event_mgr) = p_event_mgr.as_mut() {
        p_event_mgr.emit_cstr(event_type, msg);
    }
}

/// Original C function: `opj_set_default_event_handler` (openjpeg/src/lib/openjp2/event.c:142).
pub fn opj_set_default_event_handler(p_manager: &mut EventManager) {
    p_manager.set_rust_handler(EventKind::Error, opj_default_callback);
    p_manager.set_rust_handler(EventKind::Warning, opj_default_callback);
    p_manager.set_rust_handler(EventKind::Info, opj_default_callback);
}
