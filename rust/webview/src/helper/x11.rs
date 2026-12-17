//! What wry has no call for, on the helper's own Xlib connection: the children of a window, a window's background and the
//! input focus.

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

    pub fn children(&self, parent: u64) -> Vec<u64> {
        let (mut root, mut up, mut kids, mut n) = (0, 0, std::ptr::null_mut(), 0u32);
        let mut out = Vec::new();
        unsafe {
            if (self.xlib.XQueryTree)(self.dpy, parent, &mut root, &mut up, &mut kids, &mut n) != 0 && !kids.is_null() {
                out.extend((0..n as usize).map(|i| *kids.add(i)));
                (self.xlib.XFree)(kids.cast());
            }
        }
        out
    }

    /// Background none: the X server leaves what is on the screen when the window is mapped or exposed, where a
    /// background pixel (wry's container has black) is painted first.
    pub fn background_none(&self, window: u64) {
        unsafe {
            (self.xlib.XSetWindowBackgroundPixmap)(self.dpy, window, 0);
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
}
