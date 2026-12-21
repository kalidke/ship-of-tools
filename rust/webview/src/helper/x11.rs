//! What wry has no call for, on the helper's own Xlib connection: a window's background, its place and the input
//! focus.

use x11_dl::xlib::{Display, Xlib};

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
