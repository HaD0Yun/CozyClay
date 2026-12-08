//! Port of `src/viewport-visible-rect.js` (37 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.

use super::three_math::{js_max, js_min, perspective_projection, ViewOffset};
use crate::types::CamState;

/// A `DOMRect`: left, top, width, height (right = left + width, bottom = top + height).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DomRect {
	pub left: f64,
	pub top: f64,
	pub width: f64,
	pub height: f64,
}

impl DomRect {
	pub fn from_rect(r: [f64; 4]) -> DomRect {
		DomRect { left: r[0], top: r[1], width: r[2], height: r[3] }
	}
	pub fn right(&self) -> f64 {
		self.left + self.width
	}
	pub fn bottom(&self) -> f64 {
		self.top + self.height
	}
}

/// The chrome around the canvas (`.studio-left-column`, `.studio-right-column`, `.topbar`, `.studio-dock-slot`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Chrome {
	pub left_column: Option<DomRect>,
	pub right_column: Option<DomRect>,
	pub topbar: Option<DomRect>,
	pub dock: Option<DomRect>,
}

/// JS `visibleViewOffset({ canvas, leftColumn, rightColumn, topbar, dock }, aspect)`: the view offset that centres
/// the picture in the part of the canvas no chrome covers (fullWidth, fullHeight, x, y, width, height), or None.
pub fn visible_view_offset(canvas: Option<DomRect>, chrome: &Chrome, aspect: f64) -> Option<ViewOffset> {
	let canvas = canvas?;
	if !aspect.is_finite() || aspect <= 0.0 {
		return None;
	}
	let edge = |rect: Option<DomRect>, side: fn(&DomRect) -> f64, fallback: f64| match rect {
		Some(r) if r.width > 0.0 && r.height > 0.0 => side(&r),
		_ => fallback,
	};
	let left = js_max(canvas.left, edge(chrome.left_column, DomRect::right, canvas.left));
	let right = js_min(canvas.right(), edge(chrome.right_column, |r| r.left, canvas.right()));
	let top = js_max(canvas.top, edge(chrome.topbar, DomRect::bottom, canvas.top));
	let bottom = js_min(canvas.bottom(), edge(chrome.dock, |r| r.top, canvas.bottom()));
	if right - left < 50.0 || bottom - top < 50.0 {
		return None;
	}
	let center_x = (left + right) / 2.0;
	let center_y = (top + bottom) / 2.0;
	Some([canvas.width, canvas.height, canvas.left + canvas.width / 2.0 - center_x, canvas.top + canvas.height / 2.0 - center_y, canvas.width, canvas.height])
}

/// JS `updateVisibleViewOffsets` for one perspective camera (the editor or the poser camera): aspect
/// `fullWidth / fullHeight || aspect`, the view offset set or cleared, the projection recomputed.
pub fn update_visible_view_offset(camera: &mut CamState, offset: Option<ViewOffset>, aspect: f64) {
	let a = offset.map(|o| o[0] / o[1]).filter(|a| *a != 0.0 && !a.is_nan()).unwrap_or(aspect);
	camera.aspect = Some(a);
	camera.view_offset = offset;
	if let Some(fov) = camera.fov {
		camera.projection = perspective_projection(fov, a, camera.near, camera.far, camera.zoom, offset).e;
	}
}
