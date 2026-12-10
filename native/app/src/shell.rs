//! The window, the page in it, and the messages between page and app.
//!
//! Messages (README.md): the page posts `{ "id": n, "method": "<part>.<name>", "params": ... }` as JSON text; the
//! app answers by evaluating `window.__cozyclayAppAnswer(id, ok, value)` in the page (src/kernel/app-host.js).
//! `native.*` goes to `native_pictures::handle`, `stage.*` to the stage, `app.*` is answered here.

/// Runs the app until its window closes. The process exit code.
pub fn run() -> i32 {
    let _ = (crate::sidecar::Sidecar::start, crate::native_pictures::handle, crate::native_stage::Stage::handle);
    eprintln!("cozyclay-app: the window is not built yet");
    2
}
