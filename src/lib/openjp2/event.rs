use super::*;
use core::ffi::c_void;

// Translation scaffold for OpenJPEG core module `event`.

pub const EVT_ERROR: i32 = 1;
pub const EVT_WARNING: i32 = 2;
pub const EVT_INFO: i32 = 4;

pub type opj_msg_callback = unsafe fn(msg: *const i8, client_data: *mut c_void);

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_event_mgr {
    /// C type: `void *`
    pub m_error_data: *mut core::ffi::c_void,
    /// C type: `void *`
    pub m_warning_data: *mut core::ffi::c_void,
    /// C type: `void *`
    pub m_info_data: *mut core::ffi::c_void,
    /// C type: `opj_msg_callback`
    pub error_handler: Option<opj_msg_callback>,
    /// C type: `opj_msg_callback`
    pub warning_handler: Option<opj_msg_callback>,
    /// C type: `opj_msg_callback`
    pub info_handler: Option<opj_msg_callback>,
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
pub unsafe fn opj_default_callback(msg: *const i8, client_data: *mut c_void) {
    let _ = msg;
    let _ = client_data;
}

/// Original C function: `opj_event_msg` (openjpeg/src/lib/openjp2/event.c:91).
pub unsafe fn opj_event_msg(
    p_event_mgr: *mut opj_event_mgr,
    event_type: i32,
    fmt: *const i8,
) -> i32 {
    let mut msg_handler = None;
    let mut l_data = core::ptr::null_mut();

    if !p_event_mgr.is_null() {
        match event_type {
            EVT_ERROR => {
                msg_handler = (*p_event_mgr).error_handler;
                l_data = (*p_event_mgr).m_error_data;
            }
            EVT_WARNING => {
                msg_handler = (*p_event_mgr).warning_handler;
                l_data = (*p_event_mgr).m_warning_data;
            }
            EVT_INFO => {
                msg_handler = (*p_event_mgr).info_handler;
                l_data = (*p_event_mgr).m_info_data;
            }
            _ => {}
        }
        if msg_handler.is_none() {
            return 0;
        }
    } else {
        return 0;
    }

    if !fmt.is_null() && !p_event_mgr.is_null() {
        if let Some(handler) = msg_handler {
            handler(fmt, l_data);
        }
    }

    1
}

/// Original C function: `opj_set_default_event_handler` (openjpeg/src/lib/openjp2/event.c:142).
pub unsafe fn opj_set_default_event_handler(p_manager: *mut opj_event_mgr) {
    (*p_manager).m_error_data = core::ptr::null_mut();
    (*p_manager).m_warning_data = core::ptr::null_mut();
    (*p_manager).m_info_data = core::ptr::null_mut();
    (*p_manager).error_handler = Some(opj_default_callback);
    (*p_manager).info_handler = Some(opj_default_callback);
    (*p_manager).warning_handler = Some(opj_default_callback);
}
