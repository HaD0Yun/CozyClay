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

/// The letterbox bars around the shot frame in a pane, in target pixels: the pane cleared to the letterbox colour
/// and the picture drawn in `fitAspect(pane, aspect)`, so the bars are the pane minus that rect (none when it fills).
pub fn letterbox_bars(pane: [f64; 4], aspect: f64, dpr: f64, light: bool) -> Vec<Overlay> {
	let p = rect(pane);
	if p.w < 2.0 || p.h < 2.0 {
		return Vec::new();
	}
	let img = fit_aspect(p, aspect);
	let rgb = if light { letterbox_light() } else { letterbox() };
	let color = [rgb[0], rgb[1], rgb[2], 1.0];
	let quad = |x0: f64, y0: f64, x1: f64, y1: f64| Overlay::Fill {
		space: Space::Screen,
		points: vec![[(x0 * dpr) as f32, (y0 * dpr) as f32, 0.0], [(x1 * dpr) as f32, (y0 * dpr) as f32, 0.0], [(x1 * dpr) as f32, (y1 * dpr) as f32, 0.0], [(x0 * dpr) as f32, (y1 * dpr) as f32, 0.0]],
		color,
		depth_test: false,
		pick: PickId(0),
	};
	let mut bars = Vec::new();
	if img.y > p.y {
		bars.push(quad(p.x, p.y, p.x + p.w, img.y));
		bars.push(quad(p.x, img.y + img.h, p.x + p.w, p.y + p.h));
	}
	if img.x > p.x {
		bars.push(quad(p.x, p.y, img.x, p.y + p.h));
		bars.push(quad(img.x + img.w, p.y, p.x + p.w, p.y + p.h));
	}
	bars
}

/// A perspective camera's projection from its own fov, aspect and view offset (`updateProjectionMatrix`).
pub fn projection_of(cam: &CamState) -> Option<[f64; 16]> {
	Some(perspective_projection(cam.fov?, cam.aspect?, cam.near, cam.far, cam.zoom, cam.view_offset).e)
}
