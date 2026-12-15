//! The Pandore notch for Windows.
//!
//! This is the window layer: the shadow, its wings and the open panel, with
//! the hover rules. The core, the addons and the widget tree come next.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    use pandore_shell_windows::win32::window::{Options, run};

    let mut options = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo-wings" => options.demo_wings = true,
            "--seconds" => options.seconds = args.next().and_then(|v| v.parse().ok()),
            "--log" => options.log = args.next().map(Into::into),
            "--data-dir" => options.data_dir = args.next().map(Into::into),
            "--addons" => options.addons = args.next().map(Into::into),
            _ => {}
        }
    }
    if let Err(e) = run(options) {
        // No console in this subsystem: the exit code is what a caller sees.
        let _ = e;
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("pandore-shell-windows runs on Windows only");
    std::process::exit(1);
}
