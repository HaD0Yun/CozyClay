//! Pictures and video drawn by the kernel on this machine's GPU, without the page.

/// One request of the page as JSON text (`{ "method": "native.<name>", "params": ... }`); the answer as JSON text.
/// `None`: not a method of this part. May take long: the shell calls it off the window's thread.
pub fn handle(_request: &str) -> Option<String> {
    None
}
