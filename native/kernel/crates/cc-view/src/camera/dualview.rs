//! Port of `src/dualview.jsx` (499 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! `DualRender` draws one scene through up to three cameras into scissored panes of one canvas. What it decides is
//! ported here: the camera layers, which camera fills which pane (`pane_of`), each camera's projection there (the
//! editor's visible view offset, the shot camera's output aspect and optics), and the letterbox bars around the shot
//! frame (`letterbox_bars`). The edge-ink pass, the x-ray materials and the pixel-ratio drop during navigation are
//! the picture group's (cc-gpu draws the list).

use super::camera_optics::{apply_camera_optics, Optics};
use super::shot_frame::{fit_aspect, PaneRect};
use super::three_math::{orthographic_projection, perspective_projection};
use super::viewport_visible_rect::{update_visible_view_offset, visible_view_offset, Chrome, DomRect};
use crate::types::{CamState, Setup};
use cc_doc::math;
use cc_gpu::frame::{Overlay, PickId, Space};

/// JS `PLAN_LAYER`.
pub const PLAN_LAYER: u32 = 2;
/// JS `SHOT_LAYER`.
pub const SHOT_LAYER: u32 = 3;
/// JS `POSER_LAYER`.
pub const POSER_LAYER: u32 = 4;
/// JS `GIZMO_LAYER`.
pub const GIZMO_LAYER: u32 = 5;
/// JS `SHOT_ASPECT`.
pub const SHOT_ASPECT: f64 = 16.0 / 9.0;

/// three.js `Color.setHex` of an sRGB hex: each channel to linear (`SRGBToLinear`).
fn srgb_hex(hex: u32) -> [f32; 3] {
	let lin = |c: u32| {
		let c = c as f64 / 255.0;
		(if c < 0.04045 { c * 0.0773993808 } else { math::pow(c * 0.9478672986 + 0.0521327014, 2.4) }) as f32
	};
	[lin((hex >> 16) & 255), lin((hex >> 8) & 255), lin(hex & 255)]
}

/// JS `LETTERBOX` (`#1e1e1e`, linear).
pub fn letterbox() -> [f32; 3] {
	srgb_hex(0x1e1e1e)
}
/// JS `LETTERBOX_LIGHT` (`#dcdde1`, linear).
pub fn letterbox_light() -> [f32; 3] {
	srgb_hex(0xdcdde1)
}

/// The layer masks DualRender sets: shot and editor see 0, SHOT and GIZMO; the plan 0 and PLAN; the poser 0, SHOT,
/// POSER and GIZMO.
pub fn layer_mask(camera: &str) -> u32 {
	let bit = |l: u32| 1u32 << l;
	match camera {
		"shot" | "editor" => bit(0) | bit(SHOT_LAYER) | bit(GIZMO_LAYER),
		"plan" => bit(0) | bit(PLAN_LAYER),
		"poser" => bit(0) | bit(SHOT_LAYER) | bit(POSER_LAYER) | bit(GIZMO_LAYER),
		_ => bit(0),
	}
}

/// The view DualRender is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
	pub play: bool,
	pub ik: bool,
	pub look_through: bool,
}

/// Which camera fills a pane (`main` or `inset`) and the image rect inside it (fitAspect for the shot camera).
pub fn pane_of(mode: Mode, pane: &str) -> &'static str {
	match (mode.play, mode.ik, mode.look_through, pane) {
		(true, _, _, "main") => "shot",
		(true, _, _, _) => "none",
		(false, true, _, "main") => "poser",
		(false, true, _, _) => "shot",
		(false, false, false, "main") => "editor",
		(false, false, true, "main") => "shot",
		_ => "plan",
	}
}

fn rect(r: [f64; 4]) -> PaneRect {
	PaneRect { x: r[0], y: r[1], w: r[2], h: r[3] }
}

/// A camera's projection as DualRender leaves it in its pane. Perspective, main pane, not the shot camera (the
/// editor or poser eye): `updateVisibleViewOffsets` with the canvas and the chrome; the chrome is not in `Setup`,
/// so a camera that carries a view offset keeps it (it is the chrome's measure) and one without gets the canvas'
/// own. The shot camera (`shot`: true): the output aspect, the optics' shift. Orthographic (the plan): the
/// projection of its bounds (the bounds are plan-navigation.js `applyPlanView`'s, screen-handles).
pub fn pane_projection(cam: &CamState, setup: &Setup, shot: bool, shot_aspect: f64, optics: Option<&Optics>) -> CamState {
	let mut c = cam.clone();
	if c.kind == "OrthographicCamera" {
		if let Some(b) = c.ortho {
			c.projection = orthographic_projection(b, c.near, c.far, c.zoom, c.view_offset).e;
		}
		return c;
	}
	if shot {
		c.aspect = Some(shot_aspect);
		apply_camera_optics(&mut c, optics);
		return c;
	}
	let main = rect(setup.main_pane);
	let aspect = main.w / main.h;
	let offset = c.view_offset.or_else(|| visible_view_offset(Some(DomRect::from_rect(setup.canvas)), &Chrome::default(), aspect));
	update_visible_view_offset(&mut c, offset, aspect);
	c
}

/// three.js `setScissor` / `setViewport` of a rect in CSS pixels (x, y from the bottom): each number times the pixel
/// ratio, rounded (`Vector4.round`).
fn gl_rect(x: f64, y: f64, w: f64, h: f64, dpr: f64) -> [f64; 4] {
	[math::round(x * dpr), math::round(y * dpr), math::round(w * dpr), math::round(h * dpr)]
}

/// The letterbox bars DualRender leaves around the shot picture, in target pixels (top left, +y down): `clear` is
/// what `gl.clear` paints in the letterbox colour (the pane's scissor; `None` is the whole drawing buffer, as
/// look-through clears it with the scissor off) and the picture is drawn into `fitAspect(pane, aspect)`. Rects are
/// CSS pixels from the stage's top left; `buffer` is the drawing buffer (device pixels) and `stage_h` the canvas'
/// CSS height (R3F `size.height`, which `draw` flips y with). A pane narrower than 2 px draws nothing.
pub fn letterbox_bars(pane: [f64; 4], clear: Option<[f64; 4]>, aspect: f64, stage_h: f64, buffer: [f64; 2], dpr: f64, light: bool) -> Vec<Overlay> {
	let p = rect(pane);
	if p.w < 2.0 {
		return Vec::new();
	}
	let img = fit_aspect(p, aspect);
	// gl rects (x, y from the bottom, w, h) to target pixels x0, y0, x1, y1 from the top
	let top_down = |g: [f64; 4]| [g[0], buffer[1] - (g[1] + g[3]), g[0] + g[2], buffer[1] - g[1]];
	let c = match clear {
		Some(r) => top_down(gl_rect(r[0], stage_h - (r[1] + r[3]), r[2], r[3], dpr)),
		None => [0.0, 0.0, buffer[0], buffer[1]],
	};
	let i = top_down(gl_rect(img.x, stage_h - (img.y + img.h), img.w, img.h, dpr));
	let rgb = if light { letterbox_light() } else { letterbox() };
	let color = [rgb[0], rgb[1], rgb[2], 1.0];
	let quad = |x0: f64, y0: f64, x1: f64, y1: f64| Overlay::Fill {
		space: Space::Screen,
		points: vec![[x0 as f32, y0 as f32, 0.0], [x1 as f32, y0 as f32, 0.0], [x1 as f32, y1 as f32, 0.0], [x0 as f32, y1 as f32, 0.0]],
		color,
		depth_test: false,
		pick: PickId(0),
	};
	// the cleared area less the picture: full-width bands above and below it, then the sides between them
	let (iy0, iy1) = (i[1].max(c[1]).min(c[3]), i[3].min(c[3]).max(c[1]));
	let mut bars = Vec::new();
	if iy0 > c[1] {
		bars.push(quad(c[0], c[1], c[2], iy0));
	}
	if c[3] > iy1 {
		bars.push(quad(c[0], iy1, c[2], c[3]));
	}
	if iy1 > iy0 {
		if i[0] > c[0] {
			bars.push(quad(c[0], iy0, i[0].min(c[2]), iy1));
		}
		if c[2] > i[2] {
			bars.push(quad(i[2].max(c[0]), iy0, c[2], iy1));
		}
	}
	bars
}

/// A perspective camera's projection from its own fov, aspect and view offset (`updateProjectionMatrix`).
pub fn projection_of(cam: &CamState) -> Option<[f64; 16]> {
	Some(perspective_projection(cam.fov?, cam.aspect?, cam.near, cam.far, cam.zoom, cam.view_offset).e)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn rects(bars: &[Overlay]) -> Vec<[f32; 4]> {
		bars.iter()
			.map(|b| match b {
				Overlay::Fill { points, .. } => [points[0][0], points[0][1], points[2][0], points[2][1]],
				_ => panic!("a bar is a fill"),
			})
			.collect()
	}

	// The numbers below follow DualRender's draw by hand: fitAspect, then three.js rounding the scissor and the
	// viewport (CSS pixels times the pixel ratio, `Math.round`), y flipped against the CSS height.
	#[test]
	fn look_through_bars_are_the_buffer_less_the_picture() {
		// 1600 x 913 at 16:9: the picture is 1600 x 900 at y 6.5; its gl y 6.5 rounds to 7
		let bars = letterbox_bars([0.0, 0.0, 1600.0, 913.0], None, 16.0 / 9.0, 913.0, [1600.0, 913.0], 1.0, false);
		assert_eq!(rects(&bars), vec![[0.0, 0.0, 1600.0, 6.0], [0.0, 906.0, 1600.0, 913.0]]);
		// a square picture in a wide pane right of a 200 px column, pixel ratio 2: x = 200 + (1400 - 900) / 2 = 450
		let bars = letterbox_bars([200.0, 0.0, 1400.0, 900.0], None, 1.0, 900.0, [3200.0, 1800.0], 2.0, false);
		assert_eq!(rects(&bars), vec![[0.0, 0.0, 900.0, 1800.0], [2700.0, 0.0, 3200.0, 1800.0]]);
		// a pane narrower than 2 px draws nothing
		assert!(letterbox_bars([0.0, 0.0, 1.5, 900.0], None, 1.0, 900.0, [2.0, 900.0], 1.0, false).is_empty());
	}

	#[test]
	fn a_scissored_clear_keeps_the_bars_inside_the_pane() {
		let bars = letterbox_bars([100.0, 50.0, 400.0, 400.0], Some([100.0, 50.0, 400.0, 400.0]), 16.0 / 9.0, 600.0, [800.0, 600.0], 1.0, true);
		// picture 400 x 225 at y 137.5: gl y = 600 - 362.5 = 237.5 rounds to 238, so it spans 137..362
		assert_eq!(rects(&bars), vec![[100.0, 50.0, 500.0, 137.0], [100.0, 362.0, 500.0, 450.0]]);
	}
}
