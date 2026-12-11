//! Jetson only: read the screen on a thread of its own, when X reports that it changed.
//!
//! Measured on a Jetson Nano at 1080p: reading the screen (about 10 ms), converting it and waiting
//! for the hardware encoder ran one after the other on one thread, about 31 ms a frame. Here a
//! second thread reads the screen, so the reading overlaps the converting and encoding.
//!
//! Three shared memory segments take turns: one holds the picture handed to the caller, which
//! stays untouched until its next call, one a newer picture that waits to be taken, and the third
//! is free for the next read, so the caller never has to wait for a read that is under way. A new
//! picture is compared with the newest one before it, which also replaces the copy the plain
//! capturer keeps for that comparison.
//!
//! When to read. The thread has an X connection of its own and asks the DAMAGE extension to report
//! changes of the root window. Under a compositor that is one report per presented frame, always
//! for the whole screen: about two a second on an idle desktop, and during a 60 Hz animation 49 a
//! second, of which 45 gave a new picture when read at once. So the screen is read when a report
//! comes in and no picture is waiting to be taken; while one is waiting, the newer one is read
//! shortly before the caller is expected back, going by its previous interval.
//! An unchanged screen is not read at all, except for a check every CHECK_EVERY: should those
//! checks find changes that were not reported, or should there be no DAMAGE extension, the reads
//! are timed by the caller's interval alone, as they were before reports were used.
//!
//! `RUSTDESK_X11_CAPTURE_AHEAD=0` turns all of this off.

use super::ffi::*;
use super::repaint::{
    damage_extension, send_extension_request, xcb_flush, xcb_get_file_descriptor,
    xcb_poll_for_event, DAMAGE_CREATE, DAMAGE_QUERY_VERSION, DAMAGE_REPORT_RAW_RECTANGLES,
};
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
// The caller's interval is used to predict its next call only up to this.
const MAX_INTERVAL: Duration = Duration::from_millis(250);
// Reads start at least this far apart, however fast the reports come.
const MIN_GAP: Duration = Duration::from_millis(8);
// Without a report, the screen is still read this often,
const CHECK_EVERY: Duration = Duration::from_millis(250);
// and after this many changes found that way, reports are no longer relied on.
const UNREPORTED_LIMIT: u32 = 3;
// A change found that way still counts as reported if its report arrives within this.
const REPORT_GRACE: Duration = Duration::from_millis(50);
// A waiting picture older than this is not handed out while a newer one is on its way.
const MAX_STALE: Duration = Duration::from_millis(25);
const SEGMENTS: usize = 3;
// The longest a call waits for a new picture.
const MAX_BLOCK: Duration = Duration::from_millis(100);
// Timed by the caller: the longest a read is put off,
const MAX_LEAD: Duration = Duration::from_millis(50);
// a picture older than this when it is taken is read again,
const MAX_AGE: Duration = Duration::from_millis(10);
// and how long the caller waits for X before it reports that nothing changed.
const WAIT: Duration = Duration::from_secs(1);
const REPORT: Duration = Duration::from_secs(5);

struct Segment {
    shmid: i32,
    buffer: *const u8,
    removed: bool,
}

impl Segment {
    fn new(size: usize) -> io::Result<Segment> {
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
            Ok(Segment {
                shmid,
                buffer,
                removed: false,
            })
        }
    }

    // Marked for removal, the segment goes away with its last user, also when this process is
    // killed. To be called once X has it attached.
    fn remove(&mut self) {
        if !self.removed {
            unsafe {
                libc::shmctl(self.shmid, libc::IPC_RMID, ptr::null_mut());
            }
            self.removed = true;
        }
    }
}

impl Drop for Segment {
    fn drop(&mut self) {
        self.remove();
        unsafe {
            libc::shmdt(self.buffer as *mut _);
        }
    }
}

struct Grab {
    segment: usize,
    changed: bool,
    reported: Instant, // when the change was reported, or the read began
    done: Instant,
    took: Duration,
}

#[derive(Default)]
struct State {
    stop: bool,
    dead: bool,   // the reading thread has lost its X connection
    events: bool, // reads follow damage reports; otherwise the caller's interval
    reading: bool,
    grab: Option<Grab>,
    latest: Option<usize>, // segment with the last picture handed out
    last_take: Option<Instant>,
    interval: Option<Duration>, // between the caller's last two takes
    took: Duration,             // the last read
    // Following reports:
    dirty: bool,                  // damage reported since the last read began,
    dirty_since: Option<Instant>, // the first of it then
    waiting: bool,                // the caller is waiting for a picture
    // Timed by the caller:
    not_before: Option<Instant>, // a read is wanted, from then on
    // Since the last report in the log:
    reads: u32,
    new: u32,
    unreported: u32,
    read_us: u64,
}

impl State {
    // The picture that waits to be taken, if it is a new one.
    fn stock(&self) -> Option<usize> {
        self.grab.as_ref().filter(|g| g.changed).map(|g| g.segment)
    }

    // When a newer picture is read while one still waits to be taken.
    fn refresh_at(&self, now: Instant) -> Instant {
        match (self.last_take, self.interval) {
            (Some(taken), Some(interval)) => {
                taken + interval.saturating_sub(self.took + MARGIN)
            }
            _ => now,
        }
    }
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar, // for the caller; the thread is woken through its pipe
}

// What the reading thread works with. The segments outlive it: Ahead joins the thread before it
// lets go of them.
struct Reader {
    c: *mut xcb_connection_t,
    damage_event: Option<u8>,
    root: xcb_window_t,
    rect: (i16, i16, u16, u16),
    xcbid: [u32; SEGMENTS],
    buffer: [*const u8; SEGMENTS],
    size: usize,
    pipe: libc::c_int,
    shared: Arc<Shared>,
}

unsafe impl Send for Reader {}

impl Reader {
    // Takes what X has sent. True: a damage report was among it.
    unsafe fn damaged(&self) -> bool {
        let mut damaged = false;
        loop {
            let event = xcb_poll_for_event(self.c);
            if event.is_null() {
                break;
            }
            if Some(*(event as *const u8) & 0x7f) == self.damage_event {
                damaged = true;
            }
            libc::free(event);
        }
        damaged
    }

    // Sleeps until X sends something, the caller writes to the pipe, or the time is up.
    unsafe fn sleep(&self, fd: libc::c_int, timeout: Duration) {
        let mut fds = [
            libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: self.pipe,
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let ms = ((timeout.as_micros() + 999) / 1000).min(1000) as libc::c_int;
        libc::poll(fds.as_mut_ptr(), 2, ms);
        if fds[1].revents != 0 {
            let mut bytes = [0u8; 64];
            while libc::read(self.pipe, bytes.as_mut_ptr() as *mut _, bytes.len()) > 0 {}
        }
    }

    // Reads the screen into `target`. True: it is not the picture in `reference`.
    unsafe fn read(&self, target: usize, reference: Option<usize>) -> bool {
        let cookie = xcb_shm_get_image_unchecked(
            self.c,
            self.root,
            self.rect.0,
            self.rect.1,
            self.rect.2,
            self.rect.3,
            !0,
            XCB_IMAGE_FORMAT_Z_PIXMAP,
            self.xcbid[target],
            0,
        );
        let reply = xcb_shm_get_image_reply(self.c, cookie, ptr::null_mut());
        if reply.is_null() {
            return false;
        }
        libc::free(reply as *mut _);
        match reference {
            Some(reference) => {
                slice::from_raw_parts(self.buffer[target], self.size)
                    != slice::from_raw_parts(self.buffer[reference], self.size)
            }
            None => true,
        }
    }

    unsafe fn run(self) {
        let fd = xcb_get_file_descriptor(self.c);
        let mut last_start: Option<Instant> = None;
        let mut last_end = Instant::now();
        let mut unreported = 0u32;
        // A change found without a report, and when; its report may still be on its way.
        let mut suspect: Option<Instant> = None;
        loop {
            // First what xcb already holds: a reply read from the socket brings events with it,
            // which the socket then no longer announces.
            let damaged = self.damaged();
            let gone = xcb_connection_has_error(self.c) != 0;
            let now = Instant::now();
            let mut state = self.shared.state.lock().unwrap();
            if state.stop {
                break;
            }
            if gone {
                log::info!("X11 capture: the X connection is gone");
                state.dead = true;
                self.shared.wake.notify_all();
                break;
            }
            if damaged {
                state.dirty = true;
                state.dirty_since.get_or_insert(now);
                suspect = None;
            }
            if suspect.map(|t| now >= t + REPORT_GRACE).unwrap_or(false) {
                suspect = None;
                unreported += 1;
                state.unreported += 1;
                if unreported >= UNREPORTED_LIMIT && state.events {
                    state.events = false;
                    log::warn!(
                        "X11 capture: {} changes of the screen were not reported, reads are timed by the capture loop from now on",
                        unreported
                    );
                }
            }
            // When to read, and whether that read is the check without a report.
            let (at, check) = if state.events {
                if state.dirty {
                    let at = if state.grab.is_none() || state.waiting {
                        now
                    } else {
                        state.refresh_at(now)
                    };
                    (last_start.map(|t| at.max(t + MIN_GAP)).unwrap_or(at), false)
                } else if state.grab.is_none() {
                    (last_end + CHECK_EVERY, true)
                } else {
                    (now + CHECK_EVERY, false)
                }
            } else {
                (state.not_before.unwrap_or(now + WAIT), false)
            };
            let at = suspect.map(|t| at.min(t + REPORT_GRACE)).unwrap_or(at);
            if at > now + Duration::from_micros(200) {
                drop(state);
                self.sleep(fd, at - now);
                continue;
            }
            if !state.events {
                // Timed by the caller, a picture it has not taken is one it threw away.
                state.grab = None;
            }
            // The newest picture so far, and a segment that holds neither that nor the one the
            // caller is looking at. The caller may take the waiting picture during the read;
            // both stay untouched.
            let stock = state.stock();
            let reference = stock.or(state.latest);
            let target = (0..SEGMENTS)
                .find(|i| Some(*i) != stock && Some(*i) != state.latest)
                .unwrap_or(0);
            let reported = state.dirty_since.take().unwrap_or(now);
            state.dirty = false;
            state.not_before = None;
            state.reading = true;
            drop(state);

            let started = Instant::now();
            let changed = self.read(target, reference);
            let done = Instant::now();
            last_start = Some(started);
            last_end = done;
            // A change the check found: was its report just late?
            let late = check && changed && self.damaged();
            if check && changed && !late {
                suspect = Some(done);
            }

            let mut state = self.shared.state.lock().unwrap();
            state.reading = false;
            state.took = done - started;
            state.reads += 1;
            state.new += changed as u32;
            state.read_us += state.took.as_micros() as u64;
            if late {
                state.dirty = true;
                state.dirty_since.get_or_insert(done);
            }
            // Following reports, only a new picture is worth handing out, and it replaces one
            // that still waits; timed by the caller, it also has to learn that nothing changed.
            if changed || !state.events {
                state.grab = Some(Grab {
                    segment: target,
                    changed,
                    reported,
                    done,
                    took: done - started,
                });
            }
            self.shared.wake.notify_all();
        }
        xcb_disconnect(self.c);
        libc::close(self.pipe);
    }
}

pub struct Ahead {
    shared: Arc<Shared>,
    thread: Option<thread::JoinHandle<()>>,
    pipe: libc::c_int, // wakes the thread
    buffer: [*const u8; SEGMENTS],
    size: usize,
    wait: Duration, // how long a call may wait for a new picture
    taken: u32,
    again: u32,
    waited_us: u64,
    age_us: u64,
    since: Instant,
    // Dropped after the thread is joined, see Drop.
    _segments: Vec<Segment>,
}

impl Ahead {
    pub fn new(root: xcb_window_t, rect: (i16, i16, u16, u16), size: usize) -> Option<Ahead> {
        if std::env::var(ENV_SWITCH).map(|v| v == "0").unwrap_or(false) {
            return None;
        }
        unsafe {
            let mut segments = Vec::new();
            for _ in 0..SEGMENTS {
                match Segment::new(size) {
                    Ok(segment) => segments.push(segment),
                    Err(e) => {
                        log::warn!(
                            "X11: the screen is not read on its own thread, shared memory: {}",
                            e
                        );
                        return None;
                    }
                }
            }
            // A connection of its own: the reports arrive on it, and nothing else waits on it.
            let c = xcb_connect(ptr::null(), ptr::null_mut());
            if c.is_null() {
                return None;
            }
            if xcb_connection_has_error(c) != 0 {
                xcb_disconnect(c);
                return None;
            }
            let mut xcbid = [0u32; SEGMENTS];
            let mut buffer = [ptr::null::<u8>(); SEGMENTS];
            for i in 0..SEGMENTS {
                xcbid[i] = xcb_generate_id(c);
                buffer[i] = segments[i].buffer;
                xcb_shm_attach(c, xcbid[i], segments[i].shmid as u32, 0);
            }
            // A round trip, after which X has attached them.
            let reply = xcb_shm_query_version_reply(c, xcb_shm_query_version(c), ptr::null_mut());
            if reply.is_null() {
                log::warn!("X11: the screen is not read on its own thread, no MIT-SHM");
                xcb_disconnect(c);
                return None;
            }
            libc::free(reply as *mut _);
            for segment in segments.iter_mut() {
                segment.remove();
            }

            let damage_event = damage_extension(c).map(|(major, first_event)| {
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
                first_event
            });
            xcb_flush(c);

            let mut pipe = [0 as libc::c_int; 2];
            if libc::pipe2(pipe.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) != 0 {
                log::warn!(
                    "X11: the screen is not read on its own thread, pipe: {}",
                    io::Error::last_os_error()
                );
                xcb_disconnect(c);
                return None;
            }
            let shared = Arc::new(Shared {
                state: Mutex::new(State {
                    events: damage_event.is_some(),
                    // The first picture is read without waiting for a report.
                    dirty: true,
                    ..Default::default()
                }),
                wake: Condvar::new(),
            });
            let reader = Reader {
                c,
                damage_event,
                root,
                rect,
                xcbid,
                buffer,
                size,
                pipe: pipe[0],
                shared: shared.clone(),
            };
            let thread = match thread::Builder::new()
                .name("x11-capture".to_owned())
                .spawn(move || reader.run())
            {
                Ok(t) => t,
                Err(e) => {
                    log::warn!("X11: the screen is not read on its own thread: {}", e);
                    xcb_disconnect(c);
                    libc::close(pipe[0]);
                    libc::close(pipe[1]);
                    return None;
                }
            };
            log::info!(
                "X11: the screen is read on its own thread, {}",
                if damage_event.is_some() {
                    "when X reports a change"
                } else {
                    "timed by the capture loop (no DAMAGE extension)"
                }
            );
            Some(Ahead {
                shared,
                thread: Some(thread),
                pipe: pipe[1],
                buffer,
                size,
                wait: Duration::from_millis(0),
                taken: 0,
                again: 0,
                waited_us: 0,
                age_us: 0,
                since: Instant::now(),
                _segments: segments,
            })
        }
    }

    /// How long `frame` may wait for a new picture; the capture loop's frame interval.
    pub fn set_wait(&mut self, wait: Duration) {
        self.wait = wait.min(MAX_BLOCK);
    }

    fn wake_thread(&self) {
        unsafe {
            libc::write(self.pipe, [1u8].as_ptr() as *const _, 1);
        }
    }

    fn report(&mut self, state: &mut State) {
        let secs = self.since.elapsed();
        if secs < REPORT {
            return;
        }
        log::info!(
            "X11 capture ({}): {} reads ({} new, {} unreported) and {} handed out in {:.1}s, read avg {:.1} ms, waited avg {:.1} ms, age avg {:.1} ms, {} waited for a newer one",
            if state.events { "on reports" } else { "timed" },
            state.reads,
            state.new,
            state.unreported,
            self.taken,
            secs.as_secs_f64(),
            state.read_us as f64 / state.reads.max(1) as f64 / 1000.0,
            self.waited_us as f64 / self.taken.max(1) as f64 / 1000.0,
            self.age_us as f64 / self.taken.max(1) as f64 / 1000.0,
            self.again
        );
        state.reads = 0;
        state.new = 0;
        state.unreported = 0;
        state.read_us = 0;
        self.taken = 0;
        self.again = 0;
        self.waited_us = 0;
        self.age_us = 0;
        self.since = Instant::now();
    }

    pub fn frame(&mut self) -> io::Result<&[u8]> {
        let called = Instant::now();
        let shared = self.shared.clone();
        let mut state = shared.state.lock().unwrap();
        if state.dead {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        if state.events {
            // The picture that waits, if any, and whether it is worth waiting for a newer one.
            let had = state.grab.as_ref().map(|g| g.done);
            let stale = had
                .map(|done| called.saturating_duration_since(done) > MAX_STALE)
                .unwrap_or(true);
            if stale && (had.is_none() || state.dirty || state.reading) {
                if had.is_some() {
                    self.again += 1;
                }
                state.waiting = true;
                if state.dirty && !state.reading {
                    self.wake_thread();
                }
                let deadline = called + self.wait;
                while state.events && !state.dead {
                    if state.grab.as_ref().map(|g| g.done) != had {
                        break; // a newer picture
                    }
                    if had.is_some() && !state.dirty && !state.reading {
                        break; // the read found nothing new
                    }
                    let left = match deadline.checked_duration_since(Instant::now()) {
                        Some(left) if left > Duration::from_micros(100) => left,
                        _ => break,
                    };
                    state = shared.wake.wait_timeout(state, left).unwrap().0;
                }
                state.waiting = false;
            }
        } else {
            // A picture that has been lying around is not the screen any more.
            if let Some(g) = state.grab.as_ref() {
                if called.saturating_duration_since(g.done) > MAX_AGE {
                    state.grab = None;
                    self.again += 1;
                }
            }
            if state.grab.is_none() {
                if !state.reading {
                    // Not read yet (first call, put off for later, or just thrown away): now.
                    state.not_before = Some(called);
                    self.wake_thread();
                }
                while state.grab.is_none() && !state.dead {
                    let left = match WAIT.checked_sub(called.elapsed()) {
                        Some(left) => left,
                        // X is not answering. The read stays under way and is picked up later.
                        None => break,
                    };
                    state = shared.wake.wait_timeout(state, left).unwrap().0;
                }
            }
        }
        let grab = match state.grab.take() {
            Some(grab) => grab,
            None => {
                self.report(&mut state);
                return Err(io::ErrorKind::WouldBlock.into());
            }
        };
        let taken = Instant::now();
        if grab.changed {
            state.latest = Some(grab.segment);
        }
        let interval = state
            .last_take
            .and_then(|t| taken.checked_duration_since(t));
        state.last_take = Some(taken);
        state.interval = interval.filter(|i| *i <= MAX_INTERVAL);
        if !state.events {
            // Have the next read end shortly before the next call, going by the last interval.
            let lead = interval
                .and_then(|i| i.checked_sub(grab.took + MARGIN))
                .unwrap_or_default()
                .min(MAX_LEAD);
            state.not_before = Some(taken + lead);
            self.wake_thread();
        }
        self.taken += 1;
        self.waited_us += (taken - called).as_micros() as u64;
        self.age_us += taken.saturating_duration_since(grab.reported).as_micros() as u64;
        self.report(&mut state);
        drop(state);

        if !grab.changed {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(unsafe { slice::from_raw_parts(self.buffer[grab.segment], self.size) })
    }
}

impl Drop for Ahead {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().stop = true;
        self.wake_thread();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        unsafe {
            libc::close(self.pipe);
        }
    }
}
