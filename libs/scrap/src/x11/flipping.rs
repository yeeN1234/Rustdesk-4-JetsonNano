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
//! While RustDesk has it off, a property on the root window says so. A process that is killed, or
//! that exits without dropping its capturers (the service replacing `--server`, an upgrade), leaves
//! the attribute off; the property tells the next one that the setting is not somebody else's
//! choice, see `allow_again`.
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
// On the root window while flipping is off because of RustDesk. Like the attribute, it lives in
// the X server and is gone after a logout.
const MARKER: &[u8] = b"_RUSTDESK_FLIPPING_OFF";
const XCB_ATOM_CARDINAL: u32 = 6;
const XCB_PROP_MODE_REPLACE: u8 = 0;

#[repr(C)]
struct xcb_intern_atom_reply_t {
    response_type: u8,
    pad0: u8,
    sequence: u16,
    length: u32,
    atom: u32,
}

#[repr(C)]
struct xcb_get_property_reply_t {
    response_type: u8,
    format: u8,
    sequence: u16,
    length: u32,
    type_: u32,
    bytes_after: u32,
    value_len: u32,
    pad0: [u8; 12],
}

extern "C" {
    fn xcb_wait_for_reply(
        c: *mut xcb_connection_t,
        request: libc::c_uint,
        e: *mut *mut xcb_generic_error_t,
    ) -> *mut libc::c_void;
    fn xcb_intern_atom(
        c: *mut xcb_connection_t,
        only_if_exists: u8,
        name_len: u16,
        name: *const libc::c_char,
    ) -> xcb_void_cookie_t;
    fn xcb_intern_atom_reply(
        c: *mut xcb_connection_t,
        cookie: xcb_void_cookie_t,
        e: *mut *mut xcb_generic_error_t,
    ) -> *mut xcb_intern_atom_reply_t;
    fn xcb_change_property(
        c: *mut xcb_connection_t,
        mode: u8,
        window: xcb_window_t,
        property: u32,
        type_: u32,
        format: u8,
        data_len: u32,
        data: *const libc::c_void,
    ) -> xcb_void_cookie_t;
    fn xcb_delete_property(
        c: *mut xcb_connection_t,
        window: xcb_window_t,
        property: u32,
    ) -> xcb_void_cookie_t;
    fn xcb_get_property(
        c: *mut xcb_connection_t,
        delete: u8,
        window: xcb_window_t,
        property: u32,
        type_: u32,
        long_offset: u32,
        long_length: u32,
    ) -> xcb_void_cookie_t;
    fn xcb_get_property_reply(
        c: *mut xcb_connection_t,
        cookie: xcb_void_cookie_t,
        e: *mut *mut xcb_generic_error_t,
    ) -> *mut xcb_get_property_reply_t;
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
                if let Some(x) = connect() {
                    let now = x.allow();
                    log::info!("X11: OpenGL flipping allowed again ({:?})", now);
                    xcb_disconnect(x.c);
                }
            }
        }
    }
}

/// Allow flipping again if a RustDesk left it off: an earlier process that was killed, or this
/// one when it is about to exit without dropping its capturers. Not for a process that only looks
/// on while another one captures.
pub fn allow_again() {
    unsafe {
        if let Some(x) = connect() {
            if x.marked() {
                let now = x.allow();
                log::info!(
                    "X11: OpenGL flipping had been left off, allowed again ({:?})",
                    now
                );
            }
            xcb_disconnect(x.c);
        }
    }
}

/// Whether flipping was allowed before. `None`: it could not be turned off.
unsafe fn turn_off() -> Option<bool> {
    let x = connect()?;
    let c = x.c;
    let before = query(c, x.major, x.screen, NV_CTRL_FLIPPING_ALLOWED);
    let result = match before {
        Some(0) if x.marked() => {
            log::info!("X11: OpenGL flipping was left off by an earlier RustDesk, kept off while the screen is captured");
            Some(true)
        }
        Some(0) => {
            log::info!("X11: OpenGL flipping is already off");
            Some(false)
        }
        Some(1) => {
            // Marked first: dying in between leaves a mark without the setting, which is harmless.
            x.mark();
            set(c, x.major, x.screen, NV_CTRL_FLIPPING_ALLOWED, 0);
            if query(c, x.major, x.screen, NV_CTRL_FLIPPING_ALLOWED) == Some(0) {
                log::info!("X11: OpenGL flipping turned off while the screen is captured");
                Some(true)
            } else {
                x.unmark();
                xcb_flush(c);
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

/// An own connection to an X server that has NV-CONTROL.
struct X {
    c: *mut xcb_connection_t,
    screen: u16,
    major: u8, // major opcode of NV-CONTROL
    root: xcb_window_t,
    marker: u32, // atom of MARKER
}

impl X {
    unsafe fn marked(&self) -> bool {
        let cookie = xcb_get_property(self.c, 0, self.root, self.marker, 0, 0, 1);
        let reply = xcb_get_property_reply(self.c, cookie, ptr::null_mut());
        if reply.is_null() {
            return false;
        }
        // Type 0: there is no such property.
        let marked = (*reply).type_ != 0;
        libc::free(reply as *mut _);
        marked
    }

    unsafe fn mark(&self) {
        let value: u32 = 1;
        xcb_change_property(
            self.c,
            XCB_PROP_MODE_REPLACE,
            self.root,
            self.marker,
            XCB_ATOM_CARDINAL,
            32,
            1,
            &value as *const u32 as *const libc::c_void,
        );
    }

    unsafe fn unmark(&self) {
        xcb_delete_property(self.c, self.root, self.marker);
    }

    /// Flipping allowed and the mark gone; returns the attribute as the server then has it.
    unsafe fn allow(&self) -> Option<i32> {
        set(self.c, self.major, self.screen, NV_CTRL_FLIPPING_ALLOWED, 1);
        self.unmark();
        // The round trip also gets the two requests above to the server.
        query(self.c, self.major, self.screen, NV_CTRL_FLIPPING_ALLOWED)
    }
}

unsafe fn connect() -> Option<X> {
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
    let mut roots = xcb_setup_roots_iterator(xcb_get_setup(c));
    for _ in 0..screen {
        if roots.rem > 1 {
            xcb_screen_next(&mut roots);
        }
    }
    let root = if roots.rem > 0 && !roots.data.is_null() {
        Some((*roots.data).root)
    } else {
        None
    };
    let cookie = xcb_intern_atom(c, 0, MARKER.len() as u16, MARKER.as_ptr() as *const libc::c_char);
    let reply = xcb_intern_atom_reply(c, cookie, ptr::null_mut());
    let marker = if reply.is_null() {
        None
    } else {
        let atom = (*reply).atom;
        libc::free(reply as *mut _);
        Some(atom).filter(|a| *a != 0)
    };
    match (major, root, marker) {
        (Some(major), Some(root), Some(marker)) => Some(X {
            c,
            screen: screen as u16,
            major,
            root,
            marker,
        }),
        _ => {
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
