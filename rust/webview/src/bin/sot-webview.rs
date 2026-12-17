//! The Linux web view helper (the crate's `helper` feature); the window starts one and speaks to it in `sot_webview::wire`.

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    sot_webview::helper::main()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("sot-webview: the helper is for Linux under X11");
    std::process::exit(1);
}
