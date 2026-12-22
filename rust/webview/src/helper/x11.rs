//! What wry has no call for, on the helper's own Xlib connection: a window's background, its place and the input
//! focus.

use std::os::fd::RawFd;

use x11_dl::xlib::{self, Display, Xlib};

pub struct X {
    xlib: Xlib,
    dpy: *mut Display,
}

impl X {
    pub fn open() -> Result<X, String> {
        let xlib = Xlib::open().map_err(|e| format!("libX11: {e}"))?;
        let dpy = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
        if dpy.is_null() {
            return Err("the X display cannot be opened".into());
        }
        Ok(X { xlib, dpy })
    }

    /// Background none: the X server leaves what is on the screen when the window is mapped or exposed, where a
    /// background pixel (wry's container has black) is painted first.
    pub fn background_none(&self, window: u64) {
        unsafe {
            (self.xlib.XSetWindowBackgroundPixmap)(self.dpy, window, 0);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// `window` is moved to (`x`, `y`) in its parent at once, which a GTK window that is not mapped does not do: GTK keeps the
    /// position until it maps the window, and a window mapped by Xlib first appears where it was.
    pub fn move_to(&self, window: u64, x: i32, y: i32) {
        unsafe {
            (self.xlib.XMoveWindow)(self.dpy, window, x, y);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// The keyboard goes to `window`, and back to its parent if it goes away.
    pub fn focus(&self, window: u64) {
        const REVERT_TO_PARENT: i32 = 2;
        unsafe {
            (self.xlib.XSetInputFocus)(self.dpy, window, REVERT_TO_PARENT, 0);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// The keyboard goes to `window` only where the program of `top` has it: it is on `top` or on a window inside it (another
    /// view of that window), or on no window. Answers whether it went. The server is held between the look and the move, so no
    /// other program takes the keyboard in between, and the window that has it cannot be gone when its parents are asked for.
    pub fn focus_from_inside(&self, top: u64, window: u64) -> bool {
        const NO_WINDOW: std::ops::RangeInclusive<u64> = 0..=1; // None, and PointerRoot
        unsafe { (self.xlib.XGrabServer)(self.dpy) };
        let mut at = self.focused();
        let nowhere = NO_WINDOW.contains(&at);
        while at != top && at != 0 && !nowhere {
            at = self.parent_of(at);
        }
        let inside = nowhere || at == top;
        if inside {
            self.focus(window);
        }
        unsafe {
            (self.xlib.XUngrabServer)(self.dpy);
            (self.xlib.XSync)(self.dpy, 0);
        }
        inside
    }

    /// This connection is told each move of the keyboard to and from `window` (`focus_moved`).
    pub fn hear_focus(&self, window: u64) {
        unsafe {
            (self.xlib.XSelectInput)(self.dpy, window, xlib::FocusChangeMask);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// The next move of the keyboard the X server has told of, oldest first: to the window heard (`true`) or away from it. Two
    /// kinds of event are no move and are passed over: that the pointer rests over the window while the keyboard comes to a
    /// window around it or leaves it, and that a program grabs the keyboard or ends its grab (a menu, a window manager's
    /// shortcut), which leaves the focus where it is.
    pub fn focus_moved(&self) -> Option<bool> {
        unsafe {
            while (self.xlib.XPending)(self.dpy) > 0 {
                let mut event = std::mem::zeroed::<xlib::XEvent>();
                (self.xlib.XNextEvent)(self.dpy, &mut event);
                let kind = event.get_type();
                if kind != xlib::FocusIn && kind != xlib::FocusOut {
                    continue;
                }
                let told = event.focus_change;
                if told.detail != xlib::NotifyPointer && told.mode != xlib::NotifyGrab && told.mode != xlib::NotifyUngrab {
                    return Some(kind == xlib::FocusIn);
                }
            }
        }
        None
    }

    /// The connection's socket, readable when the server has told of something no other call has read yet: every call that waits
    /// for the server's answer reads what came before it, so `focus_moved` is asked after those as well.
    pub fn socket(&self) -> RawFd {
        unsafe { (self.xlib.XConnectionNumber)(self.dpy) }
    }

    /// The parent of `window`, 0 for the root.
    fn parent_of(&self, window: u64) -> u64 {
        let (mut root, mut parent, mut children, mut n) = (0, 0, std::ptr::null_mut(), 0);
        unsafe {
            (self.xlib.XQueryTree)(self.dpy, window, &mut root, &mut parent, &mut children, &mut n);
            if !children.is_null() {
                (self.xlib.XFree)(children.cast());
            }
        }
        parent
    }

    /// The window that has the keyboard.
    pub fn focused(&self) -> u64 {
        let (mut window, mut revert) = (0, 0);
        unsafe { (self.xlib.XGetInputFocus)(self.dpy, &mut window, &mut revert) };
        window
    }

    /// The keys down on the keyboard now, one bit per hardware key.
    pub fn keys_down(&self) -> [u8; 32] {
        let mut keys = [0 as std::os::raw::c_char; 32];
        unsafe { (self.xlib.XQueryKeymap)(self.dpy, keys.as_mut_ptr()) };
        keys.map(|b| b as u8)
    }
}
