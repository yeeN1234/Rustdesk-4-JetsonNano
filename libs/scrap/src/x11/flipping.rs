//! Jetson only: have OpenGL present by copying instead of flipping while the screen is captured.
//!
//! Measured on a Jetson Nano (L4T R32.7.6, GNOME Shell, 60 Hz): while the compositor swaps by
//! flipping, X returns only every second frame it presents, so a capturer sees half of them, 30 a
//! second at best, and a single repaint can stay unreadable (see repaint.rs). With the driver's
//! `NV_CTRL_FLIPPING_ALLOWED` attribute off, every presented frame can be read: a 60 Hz test went
//! from 20 to 29 encoded frames a second to 31 to 33, and a single repaint was readable 32 ms later
//! on average without any extra repaint.
//!
//! The attribute is set through the NV-CONTROL extension, which needs no root, when the first
//! capturer starts, and set back when the last one is dropped. It belongs to the X server, so it is
//! also back to the default after a logout. Where it cannot be set, the capturer falls back to the
//! repaint nudge.
//!
//! `RUSTDESK_X11_NO_FLIP=0` leaves the attribute alone.

use super::ffi::*;
use super::repaint::{
    xcb_flush, xcb_protocol_request_t, xcb_query_extension, xcb_query_extension_reply,
    xcb_send_request,
};
use hbb_common::{libc, log};
use std::{
    ptr,
    sync::{Arc, Mutex, Weak},
};

const ENV_SWITCH: &str = "RUSTDESK_X11_NO_FLIP";
const XCB_REQUEST_CHECKED: libc::c_int = 1;
// From NVIDIA's nv_control.h and NVCtrl.h.
const NV_CTRL_QUERY_ATTRIBUTE: u8 = 2;
const NV_CTRL_SET_ATTRIBUTE: u8 = 3;
const NV_CTRL_FLIPPING_ALLOWED: u32 = 40;

extern "C" {
    fn xcb_wait_for_reply(
        c: *mut xcb_connection_t,
        request: libc::c_uint,
        e: *mut *mut xcb_generic_error_t,
    ) -> *mut libc::c_void;
}

lazy_static::lazy_static! {
    static ref SHARED: Mutex<Weak<NoFlip>> = Mutex::new(Weak::new());
}

pub struct NoFlip {
    // Flipping was allowed before, and is allowed again when this is dropped.
    restore: bool,
}

impl NoFlip {
    /// Flipping is off, or has been turned off, for as long as the returned value lives.
    pub fn acquire() -> Option<Arc<NoFlip>> {
        if std::env::var(ENV_SWITCH).map(|v| v == "0").unwrap_or(false) {
            return None;
        }
        let mut shared = SHARED.lock().ok()?;
        if let Some(active) = shared.upgrade() {
            return Some(active);
        }
        let restore = unsafe { turn_off()? };
        let no_flip = Arc::new(NoFlip { restore });
        *shared = Arc::downgrade(&no_flip);
        Some(no_flip)
    }
}

impl Drop for NoFlip {
    fn drop(&mut self) {
        // Held so that a capturer starting right now sees the attribute after it is set back.
        let _shared = SHARED.lock();
        if self.restore {
            unsafe {
                if let Some((c, screen, major)) = connect() {
                    set(c, major, screen, NV_CTRL_FLIPPING_ALLOWED, 1);
                    let now = query(c, major, screen, NV_CTRL_FLIPPING_ALLOWED);
                    log::info!("X11: OpenGL flipping allowed again ({:?})", now);
                    xcb_disconnect(c);
                }
            }
        }
    }
}

/// Whether flipping was allowed before. `None`: it could not be turned off.
unsafe fn turn_off() -> Option<bool> {
    let (c, screen, major) = connect()?;
    let before = query(c, major, screen, NV_CTRL_FLIPPING_ALLOWED);
    let result = match before {
        Some(0) => {
            log::info!("X11: OpenGL flipping is already off");
            Some(false)
        }
        Some(1) => {
            set(c, major, screen, NV_CTRL_FLIPPING_ALLOWED, 0);
            if query(c, major, screen, NV_CTRL_FLIPPING_ALLOWED) == Some(0) {
                log::info!("X11: OpenGL flipping turned off while the screen is captured");
                Some(true)
            } else {
                log::warn!("X11: OpenGL flipping could not be turned off");
                None
            }
        }
        _ => {
            log::info!("X11: no flipping attribute ({:?})", before);
            None
        }
    };
    xcb_disconnect(c);
    result
}

/// An own connection, its screen number and the major opcode of NV-CONTROL.
unsafe fn connect() -> Option<(*mut xcb_connection_t, u16, u8)> {
    let mut screen: i32 = 0;
    let c = xcb_connect(ptr::null(), &mut screen);
    if c.is_null() {
        return None;
    }
    if xcb_connection_has_error(c) != 0 {
        xcb_disconnect(c);
        return None;
    }
    let name = b"NV-CONTROL";
    let cookie = xcb_query_extension(c, name.len() as u16, name.as_ptr() as *const libc::c_char);
    let reply = xcb_query_extension_reply(c, cookie, ptr::null_mut());
    let major = if reply.is_null() {
        None
    } else {
        let major = if (*reply).present != 0 {
            Some((*reply).major_opcode)
        } else {
            None
        };
        libc::free(reply as *mut _);
        major
    };
    match major {
        Some(major) => Some((c, screen as u16, major)),
        None => {
            xcb_disconnect(c);
            None
        }
    }
}

/// Send an NV-CONTROL request about an attribute of an X screen. libXNVCtrl is not part of L4T, and
/// the two requests needed here are a few words each.
unsafe fn send(
    c: *mut xcb_connection_t,
    major: u8,
    minor: u8,
    screen: u16,
    attribute: u32,
    value: Option<i32>,
) -> libc::c_uint {
    let [id_low, id_high] = screen.to_ne_bytes();
    let mut words: Vec<u32> = vec![
        // Major and minor opcode, then the length, which xcb fills in.
        u32::from_ne_bytes([major, minor, 0, 0]),
        // Target id, then target type 0: an X screen.
        u32::from_ne_bytes([id_low, id_high, 0, 0]),
        // Display mask.
        0,
        attribute,
    ];
    if let Some(value) = value {
        words.push(value as u32);
    }
    // xcb_send_request may use the two entries in front of the vector it is given.
    let mut vector: [libc::iovec; 3] = std::mem::zeroed();
    vector[2].iov_base = words.as_mut_ptr() as *mut _;
    vector[2].iov_len = words.len() * 4;
    let request = xcb_protocol_request_t {
        count: 1,
        ext: ptr::null_mut(),
        opcode: major,
        isvoid: if value.is_some() { 1 } else { 0 },
    };
    let flags = if value.is_some() {
        0
    } else {
        XCB_REQUEST_CHECKED
    };
    xcb_send_request(c, flags, vector.as_mut_ptr().add(2), &request)
}

unsafe fn query(c: *mut xcb_connection_t, major: u8, screen: u16, attribute: u32) -> Option<i32> {
    let sequence = send(c, major, NV_CTRL_QUERY_ATTRIBUTE, screen, attribute, None);
    let reply = xcb_wait_for_reply(c, sequence, ptr::null_mut());
    if reply.is_null() {
        return None;
    }
    // Reply: type, pad, sequence, length, then flags (not 0: the attribute exists) and the value.
    let words = reply as *const u32;
    let value = if *words.add(2) != 0 {
        Some(*words.add(3) as i32)
    } else {
        None
    };
    libc::free(reply);
    value
}

unsafe fn set(c: *mut xcb_connection_t, major: u8, screen: u16, attribute: u32, value: i32) {
    send(c, major, NV_CTRL_SET_ATTRIBUTE, screen, attribute, Some(value));
    xcb_flush(c);
}
