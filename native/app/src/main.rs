//! The CozyClay app: one window around the Studio's panels. No address to type and no browser to open: the app
//! starts the Studio's own launcher, shows its page in a window, and lets the kernel draw on this machine's GPU.
//! Four parts, one file each (README.md):
mod native_pictures; // pictures and video drawn by the kernel on this machine's GPU, without the page
mod native_stage; // the live stage drawn by the kernel under the panels
mod shell; // the window, the page in it, the messages between page and app
mod sidecar; // the Studio's launcher and agent, started and stopped by this app

fn main() {
    // `--native <request file>`: the native pictures answered with no window (native_pictures.rs)
    if let Some(code) = native_pictures::cli(&std::env::args().skip(1).collect::<Vec<_>>()) {
        std::process::exit(code);
    }
    std::process::exit(shell::run());
}
