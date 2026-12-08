//! Port of `src/viewport-tools.js` (25 lines at 251d40bb), lane screen-handles: the viewport's tool toggles. The JS
//! keeps them in the viewer's browser storage; the session keeps them here. Defaults: all off.

/// `viewportTools()`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewportTools {
	pub xray: bool,
	pub surface_snap: bool,
	pub measure: bool,
	pub annotate: bool,
}

impl ViewportTools {
	/// `setViewportTool(name, value)` (an unknown name changes nothing).
	pub fn set(&mut self, name: &str, value: bool) {
		match name {
			"xray" => self.xray = value,
			"surfaceSnap" => self.surface_snap = value,
			"measure" => self.measure = value,
			"annotate" => self.annotate = value,
			_ => {}
		}
	}
	/// `toggleViewportTool(name)`.
	pub fn toggle(&mut self, name: &str) {
		let now = match name {
			"xray" => self.xray,
			"surfaceSnap" => self.surface_snap,
			"measure" => self.measure,
			"annotate" => self.annotate,
			_ => return,
		};
		self.set(name, !now);
	}
}
