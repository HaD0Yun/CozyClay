//! The live stage drawn by the kernel on a surface of the app's window, under the panels.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::sync::Arc;

/// The native stage of one window.
pub struct Stage;

impl Stage {
    /// Makes the stage on `window`. `None`: the native stage is switched off or cannot be made here; the page then
    /// draws the stage itself, as in a browser.
    pub fn attach<W>(_window: Arc<W>) -> Option<Stage>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        None
    }

    /// One request of the page as JSON text (`{ "method": "stage.<name>", "params": ... }`); the answer as JSON
    /// text. `None`: not a method of this part.
    pub fn handle(&mut self, _request: &str) -> Option<String> {
        None
    }

    /// The window's size in physical pixels changed.
    pub fn resize(&mut self, _width: u32, _height: u32) {}

    /// Draws one frame. Called by the shell when the window asks for a redraw.
    pub fn redraw(&mut self) {}
}
