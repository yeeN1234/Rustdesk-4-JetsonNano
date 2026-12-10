//! Jetson only: read the next picture from X while the previous one is converted and encoded.
//!
//! Measured on a Jetson Nano at 1080p: reading the screen, converting it and waiting for the
//! hardware encoder ran one after the other on one thread, about 31 ms a frame, 31 to 33 frames a
//! second, while X had 42 to 49 different pictures a second to read. Here a second thread reads
//! the screen, so the reading overlaps the converting and encoding.
//!
//! Two shared memory segments take turns. The picture handed to the caller stays untouched until
//! its next call; meanwhile the next one is read into the other segment and compared with it, which
//! also replaces the copy the plain capturer keeps for that comparison.
//!
//! A read is timed to end shortly before the caller comes back, going by its previous interval, so
//! a picture is not older when it is taken than it would be without this. One that has been lying
//! for longer than MAX_AGE is read again.
//!
//! `RUSTDESK_X11_CAPTURE_AHEAD=0` turns it off.

use super::ffi::*;
use hbb_common::{libc, log};
use std::{
    io, ptr, slice,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

const ENV_SWITCH: &str = "RUSTDESK_X11_CAPTURE_AHEAD";
// A read is meant to end this long before the caller comes back.
const MARGIN: Duration = Duration::from_millis(2);
// The longest a read is put off.
const MAX_LEAD: Duration = Duration::from_millis(50);
// A picture older than this when it is taken is read again.
const MAX_AGE: Duration = Duration::from_millis(10);
// How long the caller waits for X before it reports that nothing changed.
const WAIT: Duration = Duration::from_secs(1);
const REPORT: Duration = Duration::from_secs(5);

struct Segment {
    server: *mut xcb_connection_t,
    shmid: i32,
    xcbid: u32,
    buffer: *const u8,
}

impl Segment {
    fn new(server: *mut xcb_connection_t, size: usize) -> io::Result<Segment> {
        unsafe {
            let shmid = libc::shmget(libc::IPC_PRIVATE, size, libc::IPC_CREAT | 0o777);
            if shmid == -1 {
                return Err(io::Error::last_os_error());
            }
            let buffer = libc::shmat(shmid, ptr::null(), libc::SHM_RDONLY) as *const u8;
            if buffer as isize == -1 {
                let e = io::Error::last_os_error();
                libc::shmctl(shmid, libc::IPC_RMID, ptr::null_mut());
                return Err(e);
            }
            let xcbid = xcb_generate_id(server);
            xcb_shm_attach(server, xcbid, shmid as u32, 0);
            Ok(Segment {
                server,
                shmid,
                xcbid,
                buffer,
            })
        }
    }
}

impl Drop for Segment {
    fn drop(&mut self) {
        unsafe {
            xcb_shm_detach(self.server, self.xcbid);
            libc::shmdt(self.buffer as *mut _);
            libc::shmctl(self.shmid, libc::IPC_RMID, ptr::null_mut());
        }
    }
}

struct Request {
    target: usize,  // segment to read into
    compare: bool,  // the other segment holds the picture to compare with
    not_before: Instant,
}

struct Grab {
    segment: usize,
    changed: bool,
    done: Instant,
    took: Duration,
}

#[derive(Default)]
struct State {
    request: Option<Request>,
    reading: bool,
    grab: Option<Grab>,
    stop: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

// What the reading thread works with. The connection and the segments outlive it: Ahead joins
// the thread before it lets go of them.
struct Reader {
    server: *mut xcb_connection_t,
    root: xcb_window_t,
    rect: (i16, i16, u16, u16),
    xcbid: [u32; 2],
    buffer: [*const u8; 2],
    size: usize,
    shared: Arc<Shared>,
}

unsafe impl Send for Reader {}

impl Reader {
    fn run(self) {
        loop {
            let request = {
                let mut state = self.shared.state.lock().unwrap();
                loop {
                    if state.stop {
                        return;
                    }
                    let wait = match state.request.as_ref() {
                        Some(r) => r.not_before.checked_duration_since(Instant::now()),
                        None => Some(WAIT),
                    };
                    match wait {
                        Some(d) if d > Duration::from_micros(200) => {
                            state = self.shared.wake.wait_timeout(state, d).unwrap().0;
                        }
                        _ => {
                            if let Some(r) = state.request.take() {
                                state.reading = true;
                                break r;
                            }
                        }
                    }
                }
            };
            let started = Instant::now();
            let changed = unsafe {
                let cookie = xcb_shm_get_image_unchecked(
                    self.server,
                    self.root,
                    self.rect.0,
                    self.rect.1,
                    self.rect.2,
                    self.rect.3,
                    !0,
                    XCB_IMAGE_FORMAT_Z_PIXMAP,
                    self.xcbid[request.target],
                    0,
                );
                let reply = xcb_shm_get_image_reply(self.server, cookie, ptr::null_mut());
                libc::free(reply as *mut _);
                !request.compare
                    || slice::from_raw_parts(self.buffer[request.target], self.size)
                        != slice::from_raw_parts(self.buffer[1 - request.target], self.size)
            };
            let done = Instant::now();
            let mut state = self.shared.state.lock().unwrap();
            state.reading = false;
            state.grab = Some(Grab {
                segment: request.target,
                changed,
                done,
                took: done - started,
            });
            self.shared.wake.notify_all();
        }
    }
}

#[derive(Default)]
struct Stats {
    taken: u32,
    changed: u32,
    again: u32,
    read_us: u64,
    waited_us: u64,
}

pub struct Ahead {
    shared: Arc<Shared>,
    thread: Option<thread::JoinHandle<()>>,
    buffer: [*const u8; 2],
    size: usize,
    latest: Option<usize>, // segment with the last picture handed out
    last_take: Option<Instant>,
    stats: Stats,
    stats_since: Instant,
    // Dropped after the thread is joined, see Drop.
    _segments: [Segment; 2],
}

impl Ahead {
    pub fn new(
        server: *mut xcb_connection_t,
        root: xcb_window_t,
        rect: (i16, i16, u16, u16),
        size: usize,
    ) -> Option<Ahead> {
        if std::env::var(ENV_SWITCH).map(|v| v == "0").unwrap_or(false) {
            return None;
        }
        let segments = match (Segment::new(server, size), Segment::new(server, size)) {
            (Ok(a), Ok(b)) => [a, b],
            (Err(e), _) | (_, Err(e)) => {
                log::warn!("X11: no capture ahead, shared memory: {}", e);
                return None;
            }
        };
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
        });
        let buffer = [segments[0].buffer, segments[1].buffer];
        let reader = Reader {
            server,
            root,
            rect,
            xcbid: [segments[0].xcbid, segments[1].xcbid],
            buffer,
            size,
            shared: shared.clone(),
        };
        let thread = match thread::Builder::new()
            .name("x11-capture".to_owned())
            .spawn(move || reader.run())
        {
            Ok(t) => t,
            Err(e) => {
                log::warn!("X11: no capture ahead, thread: {}", e);
                return None;
            }
        };
        log::info!("X11: the screen is read ahead on its own thread");
        Some(Ahead {
            shared,
            thread: Some(thread),
            buffer,
            size,
            latest: None,
            last_take: None,
            stats: Stats::default(),
            stats_since: Instant::now(),
            _segments: segments,
        })
    }

    // The segment the next read goes into: not the one the caller may still be looking at.
    fn target(&self) -> usize {
        self.latest.map(|s| 1 - s).unwrap_or(0)
    }

    pub fn frame(&mut self) -> io::Result<&[u8]> {
        let called = Instant::now();
        let shared = self.shared.clone();
        let mut state = shared.state.lock().unwrap();
        if let Some(g) = state.grab.as_ref() {
            if called.saturating_duration_since(g.done) > MAX_AGE {
                state.grab = None;
                self.stats.again += 1;
            }
        }
        if state.grab.is_none() {
            if !state.reading {
                // Not read yet (first call, put off for later, or just thrown away): now.
                state.request = Some(Request {
                    target: self.target(),
                    compare: self.latest.is_some(),
                    not_before: called,
                });
                shared.wake.notify_all();
            }
            while state.grab.is_none() {
                let left = match WAIT.checked_sub(called.elapsed()) {
                    Some(left) => left,
                    // X is not answering. The read stays under way and is picked up later.
                    None => return Err(io::ErrorKind::WouldBlock.into()),
                };
                state = shared.wake.wait_timeout(state, left).unwrap().0;
            }
        }
        let grab = match state.grab.take() {
            Some(grab) => grab,
            None => return Err(io::ErrorKind::WouldBlock.into()),
        };
        let taken = Instant::now();
        if grab.changed {
            self.latest = Some(grab.segment);
        }
        // Have the next read end shortly before the next call, going by the last interval.
        let lead = self
            .last_take
            .and_then(|t| taken.checked_duration_since(t))
            .and_then(|interval| interval.checked_sub(grab.took + MARGIN))
            .unwrap_or_default()
            .min(MAX_LEAD);
        self.last_take = Some(taken);
        state.request = Some(Request {
            target: self.target(),
            compare: self.latest.is_some(),
            not_before: taken + lead,
        });
        shared.wake.notify_all();
        drop(state);

        self.stats.taken += 1;
        self.stats.changed += grab.changed as u32;
        self.stats.read_us += grab.took.as_micros() as u64;
        self.stats.waited_us += (taken - called).as_micros() as u64;
        let secs = self.stats_since.elapsed();
        if secs >= REPORT {
            let n = self.stats.taken as f64;
            log::info!(
                "X11 capture ahead: {} pictures ({} changed) in {:.1}s, read avg {:.1} ms, waited avg {:.1} ms, {} read again",
                self.stats.taken,
                self.stats.changed,
                secs.as_secs_f64(),
                self.stats.read_us as f64 / n / 1000.0,
                self.stats.waited_us as f64 / n / 1000.0,
                self.stats.again
            );
            self.stats = Stats::default();
            self.stats_since = Instant::now();
        }

        if !grab.changed {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(unsafe { slice::from_raw_parts(self.buffer[grab.segment], self.size) })
    }
}

impl Drop for Ahead {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().stop = true;
        self.shared.wake.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
