//! The helper tests' stand-in for the window: one winit window on X11 that paints its whole client area in one color
//! through Xlib, as a frame presented in it would, and says which keys winit sees.
//!
//! Commands on stdin, one a line: `present A|B` (paint the window in that color now), `quit`. Events on stdout:
//! `window XID WIDTH HEIGHT SCALE`, `key MS TEXT ctrl=0|1 shift=0|1` (a key press winit saw, MS since the epoch),
//! `focus true|false`.

use std::io::{BufRead, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState};
use winit::platform::x11::EventLoopBuilderExtX11;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowId};

const W: u32 = 1000;
const H: u32 = 700;

enum Ev {
    Present(char),
    Quit,
}

fn emit(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

fn pixel(frame: char) -> u64 {
    match frame {
        'A' => (12 << 16) | (34 << 8) | 56,
        _ => (90 << 16) | (40 << 8) | 10,
    }
}

struct Painter {
    xlib: x11_dl::xlib::Xlib,
    dpy: *mut x11_dl::xlib::Display,
    win: u64,
    gc: x11_dl::xlib::GC,
}

impl Painter {
    fn paint(&self, frame: char) {
        unsafe {
            (self.xlib.XSetForeground)(self.dpy, self.gc, pixel(frame));
            (self.xlib.XFillRectangle)(self.dpy, self.win, self.gc, 0, 0, W, H);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }
}

struct App {
    window: Option<Window>,
    painter: Option<Painter>,
    frame: char,
    mods: ModifiersState,
}

impl ApplicationHandler<Ev> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title("stand-in window")
            .with_resizable(false)
            .with_inner_size(PhysicalSize::new(W, H))
            .with_position(PhysicalPosition::new(0, 0));
        let window = el.create_window(attrs).expect("window");
        let xid = match window.window_handle().expect("handle").as_raw() {
            RawWindowHandle::Xlib(h) => h.window as u64,
            RawWindowHandle::Xcb(h) => h.window.get() as u64,
            other => panic!("not an X window: {other:?}"),
        };
        let xlib = x11_dl::xlib::Xlib::open().expect("libX11");
        let dpy = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
        let gc = unsafe { (xlib.XCreateGC)(dpy, xid, 0, std::ptr::null_mut()) };
        self.painter = Some(Painter { xlib, dpy, win: xid, gc });
        let size = window.inner_size();
        emit(&format!("window {xid} {} {} {}", size.width, size.height, window.scale_factor()));
        self.window = Some(window);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, ev: Ev) {
        match ev {
            Ev::Present(f) => {
                self.frame = f;
                if let Some(p) = &self.painter {
                    p.paint(f);
                }
            }
            Ev::Quit => el.exit(),
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                if let Some(p) = &self.painter {
                    p.paint(self.frame);
                }
            }
            WindowEvent::Focused(f) => emit(&format!("focus {f}")),
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let text = match &event.logical_key {
                    Key::Character(c) => c.to_string(),
                    other => format!("{other:?}"),
                };
                emit(&format!(
                    "key {:.2} {text} ctrl={} shift={}",
                    ms(),
                    self.mods.control_key() as u8,
                    self.mods.shift_key() as u8
                ));
            }
            _ => {}
        }
    }
}

fn main() {
    let el = EventLoop::<Ev>::with_user_event().with_x11().build().expect("event loop");
    let proxy: EventLoopProxy<Ev> = el.create_proxy();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let ev = match line.split_once(' ') {
                Some(("present", f)) => Ev::Present(f.chars().next().unwrap_or('A')),
                _ if line == "quit" => Ev::Quit,
                _ => continue,
            };
            if proxy.send_event(ev).is_err() {
                break;
            }
        }
        let _ = proxy.send_event(Ev::Quit);
    });
    let mut app = App { window: None, painter: None, frame: 'A', mods: ModifiersState::empty() };
    el.run_app(&mut app).expect("run");
}
