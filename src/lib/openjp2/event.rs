use super::*;
use core::ffi::{c_void, CStr};
use core::fmt;

// Translation scaffold for OpenJPEG core module `event`.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventKind {
    Error,
    Warning,
    Info,
}

pub type opj_msg_callback = unsafe fn(msg: *const i8, client_data: *mut c_void);

pub enum EventHandler {
    CCallback {
        callback: opj_msg_callback,
        user_data: *mut c_void,
    },
    Rust(Box<dyn FnMut(&str)>),
}

impl fmt::Debug for EventHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CCallback { .. } => f.write_str("EventHandler::CCallback(..)"),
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
    pub fn set_c_callback(
        &mut self,
        event_type: EventKind,
        callback: Option<opj_msg_callback>,
        user_data: *mut c_void,
    ) {
        let handler = callback.map(|callback| EventHandler::CCallback {
            callback,
            user_data,
        });
        self.set_handler(event_type, handler);
    }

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

    pub unsafe fn emit_cstr(&mut self, event_type: EventKind, msg: *const i8) -> bool {
        if msg.is_null() {
            return false;
        }

        let handler = match event_type {
            EventKind::Error => self.error.as_mut(),
            EventKind::Warning => self.warning.as_mut(),
            EventKind::Info => self.info.as_mut(),
        };

        match handler {
            Some(EventHandler::CCallback {
                callback,
                user_data,
            }) => {
                callback(msg, *user_data);
                true
            }
            Some(EventHandler::Rust(handler)) => {
                let message = CStr::from_ptr(msg).to_string_lossy();
                handler(message.as_ref());
                true
            }
            None => false,
        }
    }
}

/// Original C function: `i2a` (openjpeg/src/lib/openjp2/event.c:42).
pub unsafe fn i2a(i: u32, a: *mut i8, r: u32) -> *mut i8 {
    let mut a = a;
    if i / r > 0 {
        a = i2a(i / r, a, r);
    }
    *a = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"[(i % r) as usize] as i8;
    a.add(1)
}

/// Original C function: `_itoa` (openjpeg/src/lib/openjp2/event.c:60).
pub unsafe fn itoa(i: i32, a: *mut i8, r: i32) -> *mut i8 {
    let r = if !(2..=36).contains(&r) { 10 } else { r };
    if i < 0 {
        *a = b'-' as i8;
        *i2a(i.wrapping_neg() as u32, a.add(1), r as u32) = 0;
    } else {
        *i2a(i as u32, a, r as u32) = 0;
    }
    a
}

/// Original C function: `opj_default_callback` (openjpeg/src/lib/openjp2/event.c:81).
pub fn opj_default_callback(_msg: &str) {}

/// Original C function: `opj_event_msg` (openjpeg/src/lib/openjp2/event.c:91).
pub unsafe fn opj_event_msg(
    p_event_mgr: *mut EventManager,
    event_type: EventKind,
    fmt: *const i8,
) -> bool {
    let Some(p_event_mgr) = p_event_mgr.as_mut() else {
        return false;
    };
    p_event_mgr.emit_cstr(event_type, fmt)
}

/// Original C function: `opj_set_default_event_handler` (openjpeg/src/lib/openjp2/event.c:142).
pub fn opj_set_default_event_handler(p_manager: &mut EventManager) {
    p_manager.set_rust_handler(EventKind::Error, opj_default_callback);
    p_manager.set_rust_handler(EventKind::Warning, opj_default_callback);
    p_manager.set_rust_handler(EventKind::Info, opj_default_callback);
}
