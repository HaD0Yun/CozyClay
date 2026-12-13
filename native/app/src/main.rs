//! The CozyClay app: one window around the Studio's panels. No address to type and no browser to open: the app
//! starts the Studio's own launcher, shows its page in a window, and lets the kernel draw on this machine's GPU.
//! Four parts, one file each (README.md):
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod native_pictures; // pictures and video drawn by the kernel on this machine's GPU, without the page
#[cfg(any(target_os = "macos", windows))]
mod native_stage; // the live stage drawn by the kernel under the panels
#[cfg(any(target_os = "macos", windows))]
mod shell; // the window, the page in it, the messages between page and app
mod sidecar; // the Studio's launcher and agent, started and stopped by this app

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some(sidecar::GUARD_FLAG) {
        std::process::exit(sidecar::guard_main(&args[1..]));
    }
    // The launcher starts this executable again over pipes, before any GUI or origin lock.
    if args.first().map(String::as_str) == Some("serve") {
        std::process::exit(cc_cli::serve(&args[1..]));
    }
    // `--native <request file>`: the native pictures answered with no window (native_pictures.rs)
    if let Some(code) = native_pictures::cli(&args) {
        std::process::exit(code);
    }
    #[cfg(any(target_os = "macos", windows))]
    std::process::exit(shell::run());
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        eprintln!("The Studio window requires macOS or Windows. Use --native to run headless.");
        std::process::exit(2);
    }
}
