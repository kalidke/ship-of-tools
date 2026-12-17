//! What the helper's tests share: a private X server, the stand-in window, the helper as a child process, a page server,
//! synthesized input and a reader of the X screen. Everything runs as the test's own children and ends when the rig drops.

#![allow(dead_code)]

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
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use x11_dl::xlib::{self, Xlib};
use x11_dl::xtest::Xf86vmode as XTest;

pub const PAGE: [u8; 3] = [0, 170, 0];
pub const FRAME_A: [u8; 3] = [12, 34, 56];
pub const FRAME_B: [u8; 3] = [90, 40, 10];
pub const RED: [u8; 3] = [255, 0, 0];
pub const BLUE: [u8; 3] = [0, 0, 255];
pub const BLACK: [u8; 3] = [0, 0, 0];

/// The page every view test loads: green, with a red 8 px square at its top left and a blue one at its bottom right, so
/// the rectangle it fills can be read off the screen to the pixel. It reports to the server what the view lets it see:
/// each key down, its layout size, its fragment and which host channels exist.
pub const PAGE_HTML: &str = "<!doctype html><meta charset=utf-8><style>\
html,body{margin:0;height:100%;background:#00aa00;overflow:hidden}\
#a{position:fixed;left:0;top:0;width:8px;height:8px;background:#f00}\
#b{position:fixed;right:0;bottom:0;width:8px;height:8px;background:#00f}</style>\
<div id=a></div><div id=b></div>\
<script>function rep(k,v){fetch('/rep/'+k+'?v='+encodeURIComponent(v),{cache:'no-store'})}\
addEventListener('keydown',function(e){rep('key',(e.ctrlKey?'C':'')+(e.shiftKey?'S':'')+e.key)});\
var last='';setInterval(function(){var s=innerWidth+'x'+innerHeight+' '+location.hash;if(s!=last){last=s;rep('size',innerWidth+'x'+innerHeight);rep('hash',location.hash)}},50);\
rep('chan',[typeof window.ipc,typeof window.webkit,typeof window.chrome].join('|'));\
rep('store',localStorage.getItem('k')+'|'+document.cookie);\
localStorage.setItem('k','v');document.cookie='c=1; max-age=3600';</script>";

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
            .env("NO_AT_BRIDGE", "1")
            .env("GSETTINGS_BACKEND", "memory")
            .env("LIBGL_ALWAYS_SOFTWARE", "1");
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

    pub fn motion(&self, x: i32, y: i32) {
        unsafe {
            (self.xtest.XTestFakeMotionEvent)(self.dpy, -1, x, y, 0);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }

    /// A left click at (`x`, `y`) of the screen.
    pub fn click(&self, x: i32, y: i32) {
        self.motion(x, y);
        for down in [1, 0] {
            unsafe {
                (self.xtest.XTestFakeButtonEvent)(self.dpy, 1, down, 0);
                (self.xlib.XSync)(self.dpy, 0);
            }
        }
    }

    fn key_event(&self, name: &str, down: bool) {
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
// The page server

#[derive(Clone, Debug)]
pub struct Req {
    pub host: String,
    pub path: String,
}

pub struct Server {
    pub port: u16,
    log: Arc<Mutex<Vec<Req>>>,
}

impl Server {
    /// On every IPv4 address of this computer, so a request that left the loopback would arrive.
    /// Serves `/page` (PAGE_HTML), the pages the guards tests load, `/download`, and `/rep/<name>?v=<value>` and
    /// `/probe?via=<name>` for what pages report.
    pub fn start() -> Server {
        let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let kept = log.clone();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                sot_platform::identity::peer_owner::serve_own(listener, "webview-helper-test", move |mut stream| {
                    let kept = kept.clone();
                    async move {
                        let mut head = [0u8; 4096];
                        let n = stream.read(&mut head).await.unwrap_or(0);
                        let head = String::from_utf8_lossy(&head[..n]).to_string();
                        let path = head.split(' ').nth(1).unwrap_or("/").to_string();
                        let host = head.lines().find_map(|l| l.strip_prefix("Host: ")).unwrap_or("").trim().to_string();
                        kept.lock().unwrap().push(Req { host, path: path.clone() });
                        let reply = page_for(&path, lan_address().as_deref());
                        let _ = stream.write_all(reply.as_bytes()).await;
                        let _ = stream.shutdown().await;
                    }
                })
                .await;
            });
        });
        Server { port, log }
    }

    pub fn requests(&self) -> Vec<Req> {
        self.log.lock().unwrap().clone()
    }

    /// What pages reported under `name`, oldest first.
    pub fn reports(&self, name: &str) -> Vec<String> {
        let prefix = format!("/rep/{name}?");
        self.requests()
            .iter()
            .filter(|r| r.path.starts_with(&prefix))
            .filter_map(|r| url::Url::parse(&format!("http://x{}", r.path)).ok())
            .map(|u| u.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.to_string()).unwrap_or_default())
            .collect()
    }

    /// The latest report under `name`, waiting up to `secs` for one that satisfies `want`.
    pub fn wait_report(&self, name: &str, want: impl Fn(&str) -> bool, secs: f64) -> String {
        let end = Instant::now() + Duration::from_secs_f64(secs);
        loop {
            if let Some(v) = self.reports(name).iter().rev().find(|v| want(v)) {
                return v.clone();
            }
            assert!(Instant::now() < end, "no report {name:?} that fits; the reports are {:?}", self.reports(name));
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn saw(&self, path_start: &str) -> bool {
        self.requests().iter().any(|r| r.path.starts_with(path_start))
    }
}

fn page_for(path: &str, lan: Option<&str>) -> String {
    let (kind, extra, body) = if path.starts_with("/page5") {
        // the same server by three names: loopback, localhost and this computer's own address
        let lan = lan.unwrap_or("127.0.0.1");
        let body = format!(
            "<!doctype html><script>var port=location.port;\
             ['127.0.0.1','localhost','{lan}'].forEach(function(h,i){{\
             fetch('http://'+h+':'+port+'/probe?via='+['loopback','localhost','lan'][i],{{mode:'no-cors',cache:'no-store'}}).catch(function(){{}})}})</script>"
        );
        ("text/html", "", body)
    } else if path.starts_with("/leave") {
        ("text/html", "", "<!doctype html><script>location.href='http://localhost:'+location.port+'/elsewhere'</script>".to_string())
    } else if path.starts_with("/popup") {
        ("text/html", "", "<!doctype html><a href='/elsewhere' target=_blank style='position:fixed;left:0;top:0;right:0;bottom:0'>x</a>".to_string())
    } else if path.starts_with("/get") {
        ("text/html", "", "<!doctype html><script>location.href='/download'</script>".to_string())
    } else if path.starts_with("/download") {
        ("application/octet-stream", "Content-Disposition: attachment; filename=x.bin\r\n", "x".to_string())
    } else if path.starts_with("/page") {
        ("text/html", "", PAGE_HTML.to_string())
    } else if path.starts_with("/other") {
        ("text/html", "", "<!doctype html><body style='background:#00aa00'>".to_string())
    } else {
        ("text/plain", "Access-Control-Allow-Origin: *\r\n", "ok".to_string())
    };
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\n{extra}Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// This computer's address on its network, found by asking the kernel which one a route to an outside address would use
/// (a UDP socket connected to it sends nothing).
pub fn lan_address() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let a = s.local_addr().ok()?.ip().to_string();
    (!a.starts_with("127.")).then_some(a)
}

// ---------------------------------------------------------------------------------------------------------------
// The rig

pub const RECT: Bounds = Bounds { x: 100, y: 60, width: 800, height: 500 };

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

pub fn exe(name: &str) -> std::path::PathBuf {
    let me = std::env::current_exe().unwrap();
    me.parent().unwrap().parent().unwrap().join("examples").join(name)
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
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_sot-webview"));
        self.xvfb.apply_env(&mut cmd);
        cmd.envs(env.iter().copied());
        let mut helper = Proc::spawn(cmd);
        let hello = helper.hello();
        assert_eq!(hello.protocol, wire::PROTOCOL);
        let open = wire::Command::Open { parent: self.xid, url: url.into(), bounds, chords };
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
            let row = self.screen.shot(b.x + 20, b.y + b.height as i32 / 2, b.width - 40, 1);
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
