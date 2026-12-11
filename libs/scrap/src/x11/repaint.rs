//! Jetson only: make the frame the compositor presented last readable through X.
//!
//! Measured on a Jetson Nano (L4T R32.7.6, GNOME Shell): of the frames the compositor presents, X
//! returns only every second one to a client (`xcb_shm_get_image`, `GetImage`, `CopyArea` and the
//! composite overlay window all agree). A single repaint, a typed character for example, has an even
//! chance of landing in the frame that cannot be read, and then stays invisible to the capturer until
//! something else repaints the screen.
//!
//! The DAMAGE extension reports every presented frame on the root window. After a frame that is not
//! ours, this thread changes the colour of an own 1x1 window so the compositor presents once more,
//! and repeats until that colour can be read back from the root window. Nothing is drawn while the
//! screen is idle. The capturer leaves that pixel out when it compares frames.
//!
//! While frames keep coming, an animation or a window being dragged, the next frame shows what the
//! last one could not, and following up each of them costs frame rate: a 60 Hz test encoded 19 to 21
//! frames a second with a repaint after every frame and 20 to 29 without any. So once two follow-ups
//! in a row saw other frames arrive meanwhile, frames that come closely after one another are
//! followed up only when they pause; a frame on its own, a typed character, is followed up at once.
//!
//! This is the fallback: where OpenGL flipping can be turned off (flipping.rs), every frame is
//! readable and none of this runs.
//!
//! `RUSTDESK_X11_REPAINT_NUDGE=0` turns it off.

#![allow(non_camel_case_types)]

use super::ffi::*;
use hbb_common::{libc, log};
use std::{
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, Weak,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

const ENV_SWITCH: &str = "RUSTDESK_X11_REPAINT_NUDGE";
// Colours of the pixel; close to black, and never the same twice in a row.
const TOKENS: [u32; 3] = [0x010101, 0x020202, 0x030303];
// Damage events closer together than this belong to one presented frame.
const SAME_FRAME: Duration = Duration::from_millis(5);
// While waiting for the colour: look again at least this often, and repaint again after this long.
const CHECK_EVERY: Duration = Duration::from_millis(8);
const RETRY_AFTER: Duration = Duration::from_millis(60);
// After this many follow-ups in a row that saw other frames arrive, the screen counts as streaming:
const STREAM_AFTER: u32 = 2;
// a frame this soon after the previous one is then part of the stream,
const STREAM_GAP: Duration = Duration::from_millis(100);
// which is followed up only after this long without a further frame.
const STREAM_QUIET: Duration = Duration::from_millis(50);
const WAIT_BUSY_MS: libc::c_int = 4;
const WAIT_IDLE_MS: libc::c_int = 100;

const XCB_REQUEST_DISCARD_REPLY: libc::c_int = 4;
const XCB_WINDOW_CLASS_INPUT_OUTPUT: u16 = 1;
const XCB_CW_BACK_PIXEL: u32 = 0x0002;
const XCB_CW_OVERRIDE_REDIRECT: u32 = 0x0200;
const XCB_GC_FOREGROUND: u32 = 0x0004;
pub(super) const DAMAGE_QUERY_VERSION: u8 = 0;
pub(super) const DAMAGE_CREATE: u8 = 1;
pub(super) const DAMAGE_REPORT_RAW_RECTANGLES: u32 = 0;

#[repr(C)]
#[allow(dead_code)]
pub(super) struct xcb_query_extension_reply_t {
    response_type: u8,
    pad0: u8,
    sequence: u16,
    length: u32,
    pub(super) present: u8,
    pub(super) major_opcode: u8,
    first_event: u8,
    first_error: u8,
}

#[repr(C)]
#[allow(dead_code)]
pub(super) struct xcb_protocol_request_t {
    pub(super) count: usize,
    pub(super) ext: *mut libc::c_void,
    pub(super) opcode: u8,
    pub(super) isvoid: u8,
}

#[repr(C)]
#[allow(dead_code)]
struct xcb_rectangle_t {
    x: i16,
    y: i16,
    width: u16,
    height: u16,
}

// All in libxcb itself, which ffi.rs already links.
extern "C" {
    pub(super) fn xcb_query_extension(
        c: *mut xcb_connection_t,
        name_len: u16,
        name: *const libc::c_char,
    ) -> xcb_void_cookie_t;
    pub(super) fn xcb_query_extension_reply(
        c: *mut xcb_connection_t,
        cookie: xcb_void_cookie_t,
        e: *mut *mut xcb_generic_error_t,
    ) -> *mut xcb_query_extension_reply_t;
    pub(super) fn xcb_send_request(
        c: *mut xcb_connection_t,
        flags: libc::c_int,
        vector: *mut libc::iovec,
        request: *const xcb_protocol_request_t,
    ) -> libc::c_uint;
    fn xcb_create_window(
        c: *mut xcb_connection_t,
        depth: u8,
        wid: xcb_window_t,
        parent: xcb_window_t,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        border_width: u16,
        class: u16,
        visual: xcb_visualid_t,
        value_mask: u32,
        value_list: *const libc::c_void,
    ) -> xcb_void_cookie_t;
    fn xcb_map_window(c: *mut xcb_connection_t, window: xcb_window_t) -> xcb_void_cookie_t;
    fn xcb_create_gc(
        c: *mut xcb_connection_t,
        cid: u32,
        drawable: xcb_drawable_t,
        value_mask: u32,
        value_list: *const libc::c_void,
    ) -> xcb_void_cookie_t;
    fn xcb_change_gc(
        c: *mut xcb_connection_t,
        gc: u32,
        value_mask: u32,
        value_list: *const libc::c_void,
    ) -> xcb_void_cookie_t;
    fn xcb_poly_fill_rectangle(
        c: *mut xcb_connection_t,
        drawable: xcb_drawable_t,
        gc: u32,
        rectangles_len: u32,
        rectangles: *const xcb_rectangle_t,
    ) -> xcb_void_cookie_t;
    fn xcb_get_image(
        c: *mut xcb_connection_t,
        format: u8,
        drawable: xcb_drawable_t,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        plane_mask: u32,
    ) -> xcb_void_cookie_t;
    fn xcb_get_image_reply(
        c: *mut xcb_connection_t,
        cookie: xcb_void_cookie_t,
        e: *mut *mut xcb_generic_error_t,
    ) -> *mut libc::c_void;
    fn xcb_get_image_data(reply: *const libc::c_void) -> *mut u8;
    fn xcb_get_image_data_length(reply: *const libc::c_void) -> libc::c_int;
    pub(super) fn xcb_poll_for_event(c: *mut xcb_connection_t) -> *mut libc::c_void;
    pub(super) fn xcb_flush(c: *mut xcb_connection_t) -> libc::c_int;
    pub(super) fn xcb_get_file_descriptor(c: *mut xcb_connection_t) -> libc::c_int;
}

lazy_static::lazy_static! {
    // One per process: two of them would take each other's repaints for new frames and never stop.
    static ref SHARED: Mutex<Weak<RepaintNudge>> = Mutex::new(Weak::new());
}

pub struct RepaintNudge {
    /// Position of the pixel on the root window.
    pub x: i16,
    pub y: i16,
    stop: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl RepaintNudge {
    /// The running instance, or a new one with its pixel at `x`,`y` of `root`.
    pub fn acquire(root: xcb_window_t, x: i16, y: i16) -> Option<Arc<RepaintNudge>> {
        if std::env::var(ENV_SWITCH).map(|v| v == "0").unwrap_or(false) {
            return None;
        }
        let mut shared = SHARED.lock().ok()?;
        if let Some(running) = shared.upgrade() {
            return Some(running);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let thread = std::thread::Builder::new()
            .name("x11-repaint-nudge".to_owned())
            .spawn(move || unsafe { run(stop_thread, root, x, y) })
            .ok()?;
        let nudge = Arc::new(RepaintNudge {
            x,
            y,
            stop,
            thread: Mutex::new(Some(thread)),
        });
        *shared = Arc::downgrade(&nudge);
        Some(nudge)
    }
}

impl Drop for RepaintNudge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(mut thread) = self.thread.lock() {
            if let Some(thread) = thread.take() {
                thread.join().ok();
            }
        }
    }
}

/// Major opcode and first event of the DAMAGE extension.
pub(super) unsafe fn damage_extension(c: *mut xcb_connection_t) -> Option<(u8, u8)> {
    let name = b"DAMAGE";
    let cookie = xcb_query_extension(c, name.len() as u16, name.as_ptr() as *const libc::c_char);
    let reply = xcb_query_extension_reply(c, cookie, ptr::null_mut());
    if reply.is_null() {
        return None;
    }
    let found = if (*reply).present != 0 {
        Some(((*reply).major_opcode, (*reply).first_event))
    } else {
        None
    };
    libc::free(reply as *mut _);
    found
}

/// Send an extension request by hand. libxcb-damage is not part of every L4T installation, and the
/// two requests needed here are a few words each.
pub(super) unsafe fn send_extension_request(
    c: *mut xcb_connection_t,
    major: u8,
    minor: u8,
    payload: &[u32],
    has_reply: bool,
) {
    let mut words: Vec<u32> = Vec::with_capacity(1 + payload.len());
    // Major and minor opcode, then the length, which xcb fills in.
    words.push(u32::from_ne_bytes([major, minor, 0, 0]));
    words.extend_from_slice(payload);
    // xcb_send_request may use the two entries in front of the vector it is given.
    let mut vector: [libc::iovec; 3] = std::mem::zeroed();
    vector[2].iov_base = words.as_mut_ptr() as *mut _;
    vector[2].iov_len = words.len() * 4;
    let request = xcb_protocol_request_t {
        count: 1,
        ext: ptr::null_mut(),
        opcode: major,
        isvoid: if has_reply { 0 } else { 1 },
    };
    let flags = if has_reply {
        XCB_REQUEST_DISCARD_REPLY
    } else {
        0
    };
    xcb_send_request(c, flags, vector.as_mut_ptr().add(2), &request);
}

/// The pixel at `x`,`y` of the root window as 0xRRGGBB.
unsafe fn read_pixel(c: *mut xcb_connection_t, root: xcb_window_t, x: i16, y: i16) -> Option<u32> {
    let cookie = xcb_get_image(c, XCB_IMAGE_FORMAT_Z_PIXMAP, root, x, y, 1, 1, !0);
    let reply = xcb_get_image_reply(c, cookie, ptr::null_mut());
    if reply.is_null() {
        return None;
    }
    let pixel = if xcb_get_image_data_length(reply) >= 4 {
        let data = xcb_get_image_data(reply);
        Some(u32::from_le_bytes([*data, *data.add(1), *data.add(2), 0]))
    } else {
        None
    };
    libc::free(reply);
    pixel
}

unsafe fn paint(c: *mut xcb_connection_t, window: xcb_window_t, gc: u32, colour: u32) {
    let values = [colour];
    xcb_change_gc(c, gc, XCB_GC_FOREGROUND, values.as_ptr() as *const _);
    let rectangle = xcb_rectangle_t {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };
    xcb_poly_fill_rectangle(c, window, gc, 1, &rectangle);
    xcb_flush(c);
}

unsafe fn run(stop: Arc<AtomicBool>, root: xcb_window_t, x: i16, y: i16) {
    let c = xcb_connect(ptr::null(), ptr::null_mut());
    if c.is_null() {
        return;
    }
    if xcb_connection_has_error(c) != 0 {
        log::warn!("X11 repaint nudge off: cannot connect to the X server");
        xcb_disconnect(c);
        return;
    }
    let (major, first_event) = match damage_extension(c) {
        Some(found) => found,
        None => {
            log::info!("X11 repaint nudge off: the X server has no DAMAGE extension");
            xcb_disconnect(c);
            return;
        }
    };
    // The server accepts nothing else from the extension before the version is negotiated.
    send_extension_request(c, major, DAMAGE_QUERY_VERSION, &[1, 1], true);
    let damage = xcb_generate_id(c);
    send_extension_request(
        c,
        major,
        DAMAGE_CREATE,
        &[damage, root, DAMAGE_REPORT_RAW_RECTANGLES],
        false,
    );
    let window = xcb_generate_id(c);
    let values: [u32; 2] = [0, 1]; // back pixel, override redirect
    xcb_create_window(
        c,
        0, // depth and visual of the parent
        window,
        root,
        x,
        y,
        1,
        1,
        0,
        XCB_WINDOW_CLASS_INPUT_OUTPUT,
        0,
        XCB_CW_BACK_PIXEL | XCB_CW_OVERRIDE_REDIRECT,
        values.as_ptr() as *const _,
    );
    xcb_map_window(c, window);
    let gc = xcb_generate_id(c);
    xcb_create_gc(c, gc, window, 0, ptr::null());
    xcb_flush(c);
    log::info!("X11 repaint nudge on, pixel at {},{}", x, y);

    let fd = xcb_get_file_descriptor(c);
    let mut token = 0u32;
    let mut next_token = 0usize;
    // A frame that is not ours was presented and has not been followed up yet.
    let mut dirty = false;
    // We repainted and the colour has not been read back yet.
    let mut awaiting = false;
    let mut token_ever_seen = false;
    let mut frames_since_repaint = 0u32;
    let mut repaints_in_cycle = 0u32;
    let mut last_event: Option<Instant> = None;
    // The last frame that was not ours, and when a frame still to be followed up gets its repaint.
    let mut last_real: Option<Instant> = None;
    let mut repaint_at = Instant::now();
    // Follow-ups in a row during which other frames were presented, or that were given up.
    let mut busy_cycles = 0u32;
    let mut repaint_time = Instant::now();
    let mut last_check = repaint_time;
    let (mut frames, mut cycles, mut repaints, mut gave_up) = (0u64, 0u64, 0u64, 0u64);

    while !stop.load(Ordering::Relaxed) {
        let mut damaged = false;
        loop {
            let event = xcb_poll_for_event(c);
            if event.is_null() {
                break;
            }
            if *(event as *const u8) & 0x7f == first_event {
                damaged = true;
            }
            libc::free(event);
        }
        if xcb_connection_has_error(c) != 0 {
            log::info!("X11 repaint nudge: the X connection is gone");
            break;
        }
        let mut now = Instant::now();
        let new_frame = damaged
            && last_event
                .map(|t| now.duration_since(t) > SAME_FRAME)
                .unwrap_or(true);
        if damaged {
            last_event = Some(now);
        }
        if new_frame {
            if awaiting {
                frames_since_repaint += 1;
            } else {
                let close = last_real
                    .map(|t| now.duration_since(t) < STREAM_GAP)
                    .unwrap_or(false);
                if !close {
                    busy_cycles = 0;
                }
                let streaming = busy_cycles >= STREAM_AFTER;
                last_real = Some(now);
                repaint_at = if streaming { now + STREAM_QUIET } else { now };
                dirty = true;
                frames += 1;
            }
        }
        // Reading the pixel can leave events in xcb's queue that the socket no longer announces.
        let mut look_again = false;
        if awaiting && (new_frame || now.duration_since(last_check) >= CHECK_EVERY) {
            last_check = now;
            let seen = read_pixel(c, root, x, y);
            look_again = true;
            now = Instant::now();
            if seen == Some(token) {
                token_ever_seen = true;
                awaiting = false;
                if frames_since_repaint > 1 {
                    // Something else was presented as well, possibly after our frame.
                    busy_cycles += 1;
                    dirty = true;
                    last_real = Some(now);
                    repaint_at = if busy_cycles >= STREAM_AFTER {
                        now + STREAM_QUIET
                    } else {
                        now
                    };
                } else {
                    busy_cycles = 0;
                }
            } else if now.duration_since(repaint_time) >= RETRY_AFTER {
                // Where the pixel cannot be read at all, two repaints fill both frames.
                let limit = if token_ever_seen { 4 } else { 2 };
                if repaints_in_cycle >= limit {
                    awaiting = false;
                    gave_up += 1;
                    // Not readable now, in the Activities overview for one: do not try again for
                    // every frame of an animation.
                    busy_cycles = STREAM_AFTER;
                    last_real = Some(now);
                } else {
                    token = TOKENS[next_token % TOKENS.len()];
                    next_token += 1;
                    paint(c, window, gc, token);
                    repaint_time = now;
                    frames_since_repaint = 0;
                    repaints_in_cycle += 1;
                    repaints += 1;
                }
            }
        }
        if !awaiting && dirty && now >= repaint_at {
            dirty = false;
            token = TOKENS[next_token % TOKENS.len()];
            next_token += 1;
            paint(c, window, gc, token);
            awaiting = true;
            repaint_time = now;
            last_check = now;
            frames_since_repaint = 0;
            repaints_in_cycle = 1;
            repaints += 1;
            cycles += 1;
        }
        if !look_again {
            let mut pfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let wait_ms = if awaiting {
                WAIT_BUSY_MS
            } else if dirty {
                let left = repaint_at.saturating_duration_since(now).as_millis();
                (left as libc::c_int + 1).min(WAIT_IDLE_MS)
            } else {
                WAIT_IDLE_MS
            };
            libc::poll(&mut pfd, 1, wait_ms);
        }
    }
    xcb_disconnect(c);
    log::info!(
        "X11 repaint nudge stopped: {} frames from others, {} cycles, {} repaints, gave up {} times, pixel readable: {}",
        frames,
        cycles,
        repaints,
        gave_up,
        token_ever_seen
    );
}
