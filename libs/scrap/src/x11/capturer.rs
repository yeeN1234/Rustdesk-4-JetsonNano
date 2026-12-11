use super::ffi::*;
use super::Display;
use hbb_common::libc;
use std::{io, ptr, slice};

pub struct Capturer {
    display: Display,
    shmid: i32,
    xcbid: u32,
    buffer: *const u8,

    size: usize,
    saved_raw_data: Vec<u8>, // for faster compare and copy

    // Keeps OpenGL flipping off while this capturer exists, see flipping.rs.
    #[cfg(feature = "jetson")]
    _no_flip: Option<std::sync::Arc<super::flipping::NoFlip>>,
    // Where that is not possible: keeps the repaint nudge running, see repaint.rs.
    #[cfg(feature = "jetson")]
    _nudge: Option<std::sync::Arc<super::repaint::RepaintNudge>>,
    // Where its pixel is in the captured frame, if it is inside.
    #[cfg(feature = "jetson")]
    nudge_offset: Option<usize>,
    // Reads the screen on its own thread, see ahead.rs. Not together with the nudge.
    #[cfg(feature = "jetson")]
    ahead: Option<super::ahead::Ahead>,
    // The segment is already marked for removal.
    #[cfg(feature = "jetson")]
    removed: bool,
}

impl Capturer {
    pub fn new(display: Display) -> io::Result<Capturer> {
        // Calculate dimensions.

        let pixel_width = display.pixfmt().bytes_per_pixel();
        let rect = display.rect();
        let size = (rect.w as usize) * (rect.h as usize) * pixel_width;

        // Create a shared memory segment.

        let shmid = unsafe {
            libc::shmget(
                libc::IPC_PRIVATE,
                size,
                // Everyone can do anything.
                libc::IPC_CREAT | 0o777,
            )
        };

        if shmid == -1 {
            return Err(io::Error::last_os_error());
        }

        // Attach the segment to a readable address.

        let buffer = unsafe { libc::shmat(shmid, ptr::null(), libc::SHM_RDONLY) } as *mut u8;

        if buffer as isize == -1 {
            return Err(io::Error::last_os_error());
        }

        // Attach the segment to XCB.

        let server = display.server().raw();
        let xcbid = unsafe { xcb_generate_id(server) };
        unsafe {
            xcb_shm_attach(
                server,
                xcbid,
                shmid as u32,
                0, // False, i.e. not read-only.
            );
        }

        // Marked for removal once X has it attached, the segment goes away with its last user.
        // Otherwise every `--server` that is killed or replaced leaves one behind until reboot.
        #[cfg(feature = "jetson")]
        let removed = unsafe {
            let reply =
                xcb_shm_query_version_reply(server, xcb_shm_query_version(server), ptr::null_mut());
            if reply.is_null() {
                false
            } else {
                libc::free(reply as *mut _);
                libc::shmctl(shmid, libc::IPC_RMID, ptr::null_mut()) == 0
            }
        };

        #[cfg(feature = "jetson")]
        let no_flip = super::flipping::NoFlip::acquire();
        #[cfg(feature = "jetson")]
        let (nudge, nudge_offset) = if no_flip.is_some() {
            (None, None)
        } else {
            let nudge = super::repaint::RepaintNudge::acquire(
                display.root(),
                (rect.x as i32 + rect.w as i32 - 1) as i16,
                (rect.y as i32 + rect.h as i32 - 1) as i16,
            );
            let offset = nudge.as_ref().and_then(|n| {
                let x = n.x as i32 - rect.x as i32;
                let y = n.y as i32 - rect.y as i32;
                if pixel_width == 4 && x >= 0 && y >= 0 && x < rect.w as i32 && y < rect.h as i32 {
                    Some((y as usize * rect.w as usize + x as usize) * 4)
                } else {
                    None
                }
            });
            (nudge, offset)
        };
        #[cfg(feature = "jetson")]
        let ahead = if nudge.is_none() {
            super::ahead::Ahead::new(display.root(), (rect.x, rect.y, rect.w, rect.h), size)
        } else {
            None
        };

        let c = Capturer {
            display,
            shmid,
            xcbid,
            buffer,
            size,
            saved_raw_data: Vec::new(),
            #[cfg(feature = "jetson")]
            _no_flip: no_flip,
            #[cfg(feature = "jetson")]
            _nudge: nudge,
            #[cfg(feature = "jetson")]
            nudge_offset,
            #[cfg(feature = "jetson")]
            ahead,
            #[cfg(feature = "jetson")]
            removed,
        };
        Ok(c)
    }

    pub fn display(&self) -> &Display {
        &self.display
    }

    /// How long `frame` may wait for a new picture, where it can wait at all (ahead.rs).
    #[cfg(feature = "jetson")]
    pub fn set_wait(&mut self, wait: std::time::Duration) {
        if let Some(ahead) = self.ahead.as_mut() {
            ahead.set_wait(wait);
        }
    }

    fn get_image(&self) {
        let rect = self.display.rect();
        unsafe {
            let request = xcb_shm_get_image_unchecked(
                self.display.server().raw(),
                self.display.root(),
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                !0,
                XCB_IMAGE_FORMAT_Z_PIXMAP,
                self.xcbid,
                0,
            );
            let response =
                xcb_shm_get_image_reply(self.display.server().raw(), request, ptr::null_mut());
            libc::free(response as *mut _);
        }
    }

    pub fn frame<'b>(&'b mut self) -> std::io::Result<&'b [u8]> {
        #[cfg(feature = "jetson")]
        if self.ahead.is_some() {
            return match self.ahead.as_mut() {
                Some(ahead) => ahead.frame(),
                None => Err(io::ErrorKind::WouldBlock.into()),
            };
        }
        self.get_image();
        let result = unsafe { slice::from_raw_parts(self.buffer, self.size) };
        // The pixel the repaint nudge changes is not a change of the screen.
        #[cfg(feature = "jetson")]
        if let Some(offset) = self.nudge_offset {
            let old = &mut self.saved_raw_data;
            if old.len() == result.len()
                && old[..offset] == result[..offset]
                && old[offset + 4..] == result[offset + 4..]
            {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            old.resize(result.len(), 0);
            old.copy_from_slice(result);
            return Ok(result);
        }
        crate::would_block_if_equal(&mut self.saved_raw_data, result)?;
        Ok(result)
    }
}

impl Drop for Capturer {
    fn drop(&mut self) {
        // Stops its thread.
        #[cfg(feature = "jetson")]
        {
            self.ahead = None;
        }
        unsafe {
            // Detach segment from XCB.
            xcb_shm_detach(self.display.server().raw(), self.xcbid);
            // Detach segment from our space.
            libc::shmdt(self.buffer as *mut _);
            // Destroy the shared memory segment.
            #[cfg(feature = "jetson")]
            let remove = !self.removed;
            #[cfg(not(feature = "jetson"))]
            let remove = true;
            if remove {
                libc::shmctl(self.shmid, libc::IPC_RMID, ptr::null_mut());
            }
        }
    }
}
