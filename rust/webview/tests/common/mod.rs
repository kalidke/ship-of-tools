//! What the helper's tests share: a private X server, the stand-in window, the helper as a child process, a page server,
//! synthesized input and a reader of the X screen. Everything runs as the test's own children and ends when the rig drops.

#![allow(dead_code)]

mod server;
pub use server::*;

use std::ffi::CString;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::raw::c_ulong;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sot_webview::wire::{self, Hello};
use sot_webview::{Bounds, Chord, Event};
use x11_dl::xlib::{self, Xlib};
use x11_dl::xtest::Xf86vmode as XTest;

pub const PAGE: [u8; 3] = [0, 170, 0];
pub const FRAME_A: [u8; 3] = [12, 34, 56];
pub const FRAME_B: [u8; 3] = [90, 40, 10];
pub const RED: [u8; 3] = [255, 0, 0];
pub const BLUE: [u8; 3] = [0, 0, 255];
pub const BLACK: [u8; 3] = [0, 0, 0];

// ---------------------------------------------------------------------------------------------------------------
// Processes

/// A child of the test, with its stdout read line by line on a thread; killed on drop.
pub struct Proc {
    pub child: Child,
    pub stdin: Option<ChildStdin>,
    rx: Receiver<String>,
    pub stderr: Arc<Mutex<String>>,
    pub events: Vec<Event>,
}

impl Proc {
    pub fn spawn(mut cmd: Command) -> Proc {
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("spawn");
        let out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
        let stderr = Arc::new(Mutex::new(String::new()));
        let kept = stderr.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = err.read(&mut buf) {
                if n == 0 {
                    break;
                }
                kept.lock().unwrap().push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        });
        let stdin = child.stdin.take();
        Proc { child, stdin, rx, stderr, events: Vec::new() }
    }

    pub fn send(&mut self, line: &str) {
        let s = self.stdin.as_mut().expect("stdin open");
        writeln!(s, "{line}").expect("write");
        s.flush().expect("flush");
    }

    /// The next stdout line within `secs`.
    pub fn line(&mut self, secs: f64) -> Option<String> {
        self.rx.recv_timeout(Duration::from_secs_f64(secs)).ok()
    }

    /// The helper's first line, its hello.
    pub fn hello(&mut self) -> Hello {
        let line = self.line(30.0).unwrap_or_else(|| panic!("no hello; stderr {:?}", self.stderr.lock().unwrap()));
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("a hello was expected, not {line:?}: {e}"))
    }

    /// Every event that arrives within `secs` (all kept in `events`).
    pub fn drain_for(&mut self, secs: f64) -> Vec<Event> {
        let end = Instant::now() + Duration::from_secs_f64(secs);
        let mut got = Vec::new();
        while let Some(l) = self.line(end.saturating_duration_since(Instant::now()).as_secs_f64()) {
            let event: Event = serde_json::from_str(&l).unwrap_or_else(|e| panic!("an event was expected, not {l:?}: {e}"));
            got.push(event);
        }
        self.events.extend(got.iter().cloned());
        got
    }

    /// Wait until an event satisfying `want` has arrived (one already seen counts), up to `secs`.
    pub fn wait_event(&mut self, want: impl Fn(&Event) -> bool, secs: f64) -> Event {
        let end = Instant::now() + Duration::from_secs_f64(secs);
        loop {
            if let Some(e) = self.events.iter().find(|e| want(e)) {
                return e.clone();
            }
            assert!(
                Instant::now() < end,
                "the event never came; seen {:?}; stderr {:?}",
                self.events,
                self.stderr.lock().unwrap()
            );
            self.drain_for(0.1);
        }
    }

    /// Close stdin and wait up to `secs` for the process to end; true when it did.
    pub fn end_by_eof(&mut self, secs: f64) -> bool {
        self.stdin.take();
        let end = Instant::now() + Duration::from_secs_f64(secs);
        while Instant::now() < end {
            if let Ok(Some(_)) = self.child.try_wait() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        self.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The X server and the screen

static DISPLAYS: AtomicU32 = AtomicU32::new(0);

pub struct Xvfb {
    child: Child,
    pub name: String,
    pub dir: std::path::PathBuf,
}

impl Xvfb {
    /// A private X server, 1600x1000, no window manager, and a folder for the programs on it to keep their files in.
    pub fn start() -> Xvfb {
        let n = 300 + (std::process::id() % 600) + DISPLAYS.fetch_add(1, Ordering::SeqCst) * 7;
        let name = format!(":{n}");
        let sock = format!("/tmp/.X11-unix/X{n}");
        let _ = std::fs::remove_file(&sock);
        let child = Command::new("Xvfb")
            .args([&name, "-screen", "0", "1600x1000x24", "-nolisten", "tcp", "-noreset"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("Xvfb");
        let end = Instant::now() + Duration::from_secs(10);
        while !std::path::Path::new(&sock).exists() {
            assert!(Instant::now() < end, "Xvfb did not start");
            std::thread::sleep(Duration::from_millis(20));
        }
        let dir = std::env::temp_dir().join(format!("sotwv-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["home", "data", "cache", "config", "runtime"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join("runtime"), std::fs::Permissions::from_mode(0o700)).unwrap();
        Xvfb { child, name, dir }
    }

    /// The environment of every program that runs on this display: clean, with every profile folder in the rig's.
    pub fn apply_env(&self, cmd: &mut Command) {
        cmd.env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "C.UTF-8")
            .env("DISPLAY", &self.name)
            .env("GDK_BACKEND", "x11")
            .env("HOME", self.dir.join("home"))
            .env("XDG_DATA_HOME", self.dir.join("data"))
            .env("XDG_CACHE_HOME", self.dir.join("cache"))
            .env("XDG_CONFIG_HOME", self.dir.join("config"))
            .env("XDG_RUNTIME_DIR", self.dir.join("runtime"))
            .env("TMPDIR", &self.dir)
            .env("GSETTINGS_BACKEND", "memory")
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            // The GL driver keeps compiled shaders in its own cache under the cache folder, as it does for every program;
            // the test is of what WebKit keeps, so the driver's cache is off.
            .env("MESA_SHADER_CACHE_DISABLE", "true");
        if let Some(v) = std::env::var_os("DBUS_SESSION_BUS_ADDRESS") {
            cmd.env("DBUS_SESSION_BUS_ADDRESS", v);
        }
    }
}

impl Drop for Xvfb {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// One Xlib connection of the test: the screen reader, the input source and the focus reader.
pub struct Screen {
    xlib: Xlib,
    xtest: XTest,
    dpy: *mut xlib::Display,
    root: c_ulong,
}

unsafe impl Send for Screen {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Page,
    A,
    B,
    Black,
    /// Pixels of two or more of the known colors in one read: a frame that is part one thing, part another.
    Mixed,
    Other,
}

pub struct Shot {
    w: u32,
    px: Vec<u8>, // BGRX
}

impl Shot {
    pub fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i + 2], self.px[i + 1], self.px[i]]
    }

    pub fn count(&self, c: [u8; 3]) -> usize {
        (0..self.px.len() / 4).filter(|i| self.px[i * 4 + 2] == c[0] && self.px[i * 4 + 1] == c[1] && self.px[i * 4] == c[2]).count()
    }

    pub fn class(&self) -> Class {
        let n = self.px.len() / 4;
        let counts = [(Class::Page, self.count(PAGE)), (Class::A, self.count(FRAME_A)), (Class::B, self.count(FRAME_B)), (Class::Black, self.count(BLACK))];
        if let Some((c, _)) = counts.iter().find(|(_, k)| *k == n) {
            return *c;
        }
        if counts.iter().filter(|(_, k)| *k > 0).count() >= 2 {
            Class::Mixed
        } else {
            Class::Other
        }
    }
}

impl Screen {
    pub fn open(display: &str) -> Screen {
        let xlib = Xlib::open().expect("libX11");
        let name = CString::new(display).unwrap();
        let dpy = unsafe { (xlib.XOpenDisplay)(name.as_ptr()) };
        assert!(!dpy.is_null(), "cannot open {display}");
        let root = unsafe { (xlib.XDefaultRootWindow)(dpy) };
        Screen { xlib, xtest: XTest::open().expect("libXtst"), dpy, root }
    }

    pub fn shot(&self, x: i32, y: i32, w: u32, h: u32) -> Shot {
        unsafe {
            let img = (self.xlib.XGetImage)(self.dpy, self.root, x, y, w, h, !0, xlib::ZPixmap);
            assert!(!img.is_null(), "XGetImage failed");
            let im = &*img;
            assert_eq!(im.bits_per_pixel, 32, "the screen is not 32 bits a pixel");
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for row in 0..h as usize {
                let p = (im.data as *const u8).add(row * im.bytes_per_line as usize);
                px.extend_from_slice(std::slice::from_raw_parts(p, (w * 4) as usize));
            }
            (im.funcs.destroy_image.unwrap())(img);
            Shot { w, px }
        }
    }

    /// Set the resource database on the root window, as `xrdb` does: `Xft.dpi` makes winit's scale factor and GTK's.
    pub fn set_resources(&self, text: &str) {
        unsafe {
            let prop = CString::new("RESOURCE_MANAGER").unwrap();
            let atom = (self.xlib.XInternAtom)(self.dpy, prop.as_ptr(), 0);
            (self.xlib.XChangeProperty)(self.dpy, self.root, atom, xlib::XA_STRING, 8, xlib::PropModeReplace, text.as_ptr(), text.len() as i32);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// The window that has the keyboard.
    pub fn focus(&self) -> u64 {
        let (mut w, mut r) = (0, 0);
        unsafe { (self.xlib.XGetInputFocus)(self.dpy, &mut w, &mut r) };
        w
    }

    /// Whether `window` is mapped (a parked view is, out of the window's sight).
    pub fn mapped(&self, window: u64) -> bool {
        unsafe {
            let mut a: xlib::XWindowAttributes = std::mem::zeroed();
            (self.xlib.XGetWindowAttributes)(self.dpy, window, &mut a) != 0 && a.map_state != xlib::IsUnmapped
        }
    }

    /// Another program's window takes the keyboard: a small one of this connection, mapped at (`x`, `y`) of the screen.
    pub fn other_window_takes_the_keys(&self, x: i32, y: i32) -> u64 {
        self.window_takes_the_keys(self.root, x, y)
    }

    /// A new window in `parent` takes the keyboard.
    pub fn window_takes_the_keys(&self, parent: u64, x: i32, y: i32) -> u64 {
        unsafe {
            let w = (self.xlib.XCreateSimpleWindow)(self.dpy, parent, x, y, 50, 50, 0, 0, 0);
            (self.xlib.XMapWindow)(self.dpy, w);
            (self.xlib.XSetInputFocus)(self.dpy, w, xlib::RevertToParent, xlib::CurrentTime);
            (self.xlib.XSync)(self.dpy, 0);
            w
        }
    }

    /// Puts the keyboard on `window`, as a window manager does when a person comes back to it.
    pub fn focus_on(&self, window: u64) {
        unsafe {
            (self.xlib.XSetInputFocus)(self.dpy, window, xlib::RevertToParent, xlib::CurrentTime);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// A grab of the keyboard by this connection, as a menu or a window manager's shortcut holds one, or its end: the focus stays.
    pub fn grab_the_keys(&self, held: bool) {
        unsafe {
            if held {
                let got = (self.xlib.XGrabKeyboard)(self.dpy, self.root, 0, xlib::GrabModeAsync, xlib::GrabModeAsync, xlib::CurrentTime);
                assert_eq!(got, xlib::GrabSuccess, "the keyboard could not be grabbed");
            } else {
                (self.xlib.XUngrabKeyboard)(self.dpy, xlib::CurrentTime);
            }
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    pub fn children(&self, window: u64) -> Vec<u64> {
        let (mut root, mut up, mut kids, mut n) = (0, 0, std::ptr::null_mut(), 0u32);
        let mut out = Vec::new();
        unsafe {
            if (self.xlib.XQueryTree)(self.dpy, window, &mut root, &mut up, &mut kids, &mut n) != 0 && !kids.is_null() {
                out.extend((0..n as usize).map(|i| *kids.add(i)));
                (self.xlib.XFree)(kids.cast());
            }
        }
        out
    }

    /// Whether a list or a menu shows: a window no window manager is to place, mapped on the root and larger than a point. The
    /// server is held meanwhile, since one that closes between the two questions would be an X error, which ends the test.
    pub fn popup_shows(&self) -> bool {
        unsafe { (self.xlib.XGrabServer)(self.dpy) };
        let shows = self.children(self.root).into_iter().any(|w| unsafe {
            let mut a: xlib::XWindowAttributes = std::mem::zeroed();
            let there = (self.xlib.XGetWindowAttributes)(self.dpy, w, &mut a) != 0;
            there && a.override_redirect != 0 && a.map_state == xlib::IsViewable && a.width > 10 && a.height > 10
        });
        unsafe {
            (self.xlib.XUngrabServer)(self.dpy);
            (self.xlib.XSync)(self.dpy, 0);
        }
        shows
    }

    pub fn motion(&self, x: i32, y: i32) {
        unsafe {
            (self.xtest.XTestFakeMotionEvent)(self.dpy, -1, x, y, 0);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// A left click at (`x`, `y`) of the screen.
    pub fn click(&self, x: i32, y: i32) {
        self.click_with(1, x, y);
    }

    /// A click of `button` (3 is the right one) at (`x`, `y`) of the screen.
    pub fn click_with(&self, button: u32, x: i32, y: i32) {
        self.motion(x, y);
        for down in [1, 0] {
            unsafe {
                (self.xtest.XTestFakeButtonEvent)(self.dpy, button, down, 0);
                (self.xlib.XSync)(self.dpy, 0);
            }
        }
    }

    /// A press (`down`) or a release of `name`: a key held down is repeated by the X server as it is on a desktop.
    pub fn key_event(&self, name: &str, down: bool) {
        let n = CString::new(name).unwrap();
        unsafe {
            let code = (self.xlib.XKeysymToKeycode)(self.dpy, (self.xlib.XStringToKeysym)(n.as_ptr()));
            (self.xtest.XTestFakeKeyEvent)(self.dpy, code as u32, down as i32, 0);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// One press and release of `name` with `mods` (key names such as `Control_L`) held around it.
    pub fn key(&self, name: &str, mods: &[&str]) {
        for m in mods {
            self.key_event(m, true);
        }
        self.key_event(name, true);
        self.key_event(name, false);
        for m in mods.iter().rev() {
            self.key_event(m, false);
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe { (self.xlib.XCloseDisplay)(self.dpy) };
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The rig

pub const RECT: Bounds = Bounds { x: 0, y: 0, width: 800, height: 500 };

/// Fields drop in order: the programs go before the X server they use.
pub struct Rig {
    pub helper: Option<Proc>,
    pub host: Proc,
    pub screen: Screen,
    pub server: Server,
    pub xid: u64,
    pub scale: f64,
    pub xvfb: Xvfb,
}

/// An example program of this crate: Cargo puts it in `examples`, beside the crate's own program.
pub fn exe(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_BIN_EXE_sot-webview")).with_file_name("examples").join(name)
}

impl Rig {
    /// X server, stand-in window (its first frame is A) and page server. `resources` goes into the root window's resource
    /// database before the window starts.
    pub fn start(resources: Option<&str>) -> Rig {
        let xvfb = Xvfb::start();
        let screen = Screen::open(&xvfb.name);
        if let Some(r) = resources {
            screen.set_resources(r);
        }
        let mut cmd = Command::new(exe("stand_in_window"));
        xvfb.apply_env(&mut cmd);
        let mut host = Proc::spawn(cmd);
        let line = host.line(20.0).expect("the stand-in window never said its id");
        let f: Vec<&str> = line.split(' ').collect();
        let (xid, scale) = (f[1].parse().unwrap(), f[4].parse().unwrap());
        host.send("present A");
        let end = Instant::now() + Duration::from_secs(10);
        while screen.shot(5, 5, 4, 4).class() != Class::A {
            assert!(Instant::now() < end, "the window never showed frame A");
            std::thread::sleep(Duration::from_millis(20));
        }
        Rig { xvfb, screen, host, server: Server::start(), helper: None, xid, scale }
    }

    pub fn page_url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.server.port)
    }

    /// Start the helper with `env` added to its clean environment, read its hello and send `Open` for the window.
    pub fn open_helper_with(&mut self, env: &[(&str, &str)], bounds: Bounds, url: &str, chords: Vec<Chord>) -> Hello {
        self.open_helper_allowing(env, bounds, url, chords, (Vec::new(), false))
    }

    /// The same, whose page may keep some of the chords by its title, or have them told as named where the second says so.
    pub fn open_helper_allowing(&mut self, env: &[(&str, &str)], bounds: Bounds, url: &str, chords: Vec<Chord>, (by_title, named_are_told): (sot_webview::ByTitle, bool)) -> Hello {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_sot-webview"));
        self.xvfb.apply_env(&mut cmd);
        cmd.envs(env.iter().copied());
        let mut helper = Proc::spawn(cmd);
        let hello = helper.hello();
        assert_eq!(hello.protocol, wire::PROTOCOL);
        let open = wire::Command::Open { parent: self.xid, url: url.into(), bounds, chords, by_title, named_are_told, quiet: false };
        helper.send(&serde_json::to_string(&open).unwrap());
        self.helper = Some(helper);
        hello
    }

    pub fn open_helper(&mut self, url: &str) -> Hello {
        self.open_helper_with(&[], RECT, url, vec![])
    }

    pub fn helper(&mut self) -> &mut Proc {
        self.helper.as_mut().expect("helper started")
    }

    pub fn tell(&mut self, command: wire::Command) {
        let line = serde_json::to_string(&command).unwrap();
        self.helper().send(&line);
    }

    /// Wait until the page is on the screen: the rectangle's middle row, bar its edges, is all page color.
    pub fn wait_page(&mut self, b: Bounds) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let row = self.screen.shot(20, b.height as i32 / 2, b.width - 40, 1);
            if row.class() == Class::Page {
                return;
            }
            if Instant::now() >= end {
                let seen = self.server.requests();
                let helper = self.helper.as_mut().map(|h| (h.drain_for(0.1), h.stderr.lock().unwrap().clone()));
                panic!("the page never showed: the row reads {:?}; the server saw {seen:?}; the helper said {helper:?}", row.class());
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}
