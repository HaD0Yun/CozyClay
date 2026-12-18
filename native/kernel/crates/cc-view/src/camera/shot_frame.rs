//! Port of `src/shot-frame.js` (26 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.

/// A pane rectangle as dualview keeps it: x, y (top left, CSS pixels from the stage), w, h.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneRect {
	pub x: f64,
	pub y: f64,
	pub w: f64,
	pub h: f64,
}

/// JS `fitAspect(rect, aspect)`: the largest centred sub-rect of `rect` with the given aspect.
pub fn fit_aspect(rect: PaneRect, aspect: f64) -> PaneRect {
	let mut w = rect.w;
	let mut h = w / aspect;
	if h > rect.h {
		h = rect.h;
		w = h * aspect;
	}
	PaneRect { x: rect.x + (rect.w - w) / 2.0, y: rect.y + (rect.h - h) / 2.0, w, h }
}
