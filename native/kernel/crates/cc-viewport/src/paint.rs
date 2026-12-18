//! The viewport's picture of a session: the session's draw (cc-view), bound (list.rs), drawn by cc-gpu at the size
//! the page draws its main pane, read back top row first with the overlays laid on (`Renderer::render`'s colour
//! output). Natively the read-back waits on the device; in the page `web.rs` reads the same texture back with the
//! browser's asynchronous map and finishes it here (`finish`).
use crate::list::Report;
use std::borrow::Cow;
use cc_doc::json::Value;
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::*;
use cc_view::page::session::Studio;
use cc_view::scene;
use cc_view::types::{Setup, ViewCams};

/// The word a painted frame carries in the page's QA hook and in the native tool's output: only this crate writes it.
pub const SIGN: &str = "kernel-viewport-paint";

/// The pixels the page's main pane has (CSS size times the device pixel ratio, as the canvas's drawing buffer).
pub fn target_of(setup: &Setup) -> Target {
	let w = (setup.main_pane[2] * setup.dpr).round().max(1.0) as u32;
	let h = (setup.main_pane[3] * setup.dpr).round().max(1.0) as u32;
	Target { width: w, height: h }
}

/// The session's draw as the viewport shows it now: the editor camera, or the shot camera when looking through it.
pub fn session_draw(s: &Studio) -> scene::SceneDraw {
	let cams = ViewCams { editor: s.eye.cam.clone(), shot: s.shot_camera(), look_through_shot: s.look_through_shot };
	scene::draw_at(&s.doc, s.frame, &cams, &s.setup, &s.show())
}

/// How the page's picture is drawn: the target cc-gpu draws, and the window of it the page shows (`x`, `y`, `width`,
/// `height` in the drawn target's pixels, rows top first). The two differ when the camera has a view offset.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
	pub drawn: Target,
	pub x: u32,
	pub y: u32,
	pub shown: Target,
}

/// The session's draw list for cc-gpu, with what the binding did, and how it is framed.
///
/// three.js `PerspectiveCamera.setViewOffset` (the page shifts the editor camera's window by `camera.view`, dualview)
/// has no field in `frame.rs` (PORT-PICTURE.md interface needs): the same picture is drawn as a wider frustum centred
/// on the full view, holding the shifted window, and the window is cut out of it (three's
/// `updateProjectionMatrix` with `view`: the window's edges moved by offset / full size of the frustum's extent).
pub fn session_list(s: &Studio) -> (DrawList, Report, Frame) {
	session_picture(s, Cow::Owned(session_draw(s)))
}

pub(crate) fn session_picture(s: &Studio, draw: Cow<'_, scene::SceneDraw>) -> (DrawList, Report, Frame) {
	// the editor furniture (cc-view furniture/, PORT-BIND.md): each kind's meshes and overlays after the document's
	let furniture = cc_view::furniture::all(&cc_view::furniture::Ctx { studio: s, draw: &draw });
	let scene = s.doc.get("scene").unwrap_or(&Value::Null);
	let (mut list, report) = match draw {
		Cow::Owned(draw) => crate::list::gpu_list_owned(draw, scene),
		Cow::Borrowed(draw) => crate::list::gpu_list(draw, scene),
	};
	cc_view::furniture::merge(&mut list, furniture);
	let cam = if s.look_through_shot { s.shot_camera() } else { s.eye.cam.clone() };
	let frame = framed(&mut list, &cam, &s.setup);
	// Annotate's marks, editor furniture as well (annotate_pen.rs)
	crate::annotate_pen::overlays(s, &mut list, &frame);
	(list, report, frame)
}

/// How `list` is drawn for the page's main pane through `cam`: its projection widened over a view offset, and the
/// window of the drawn target the page shows (see [`session_list`]).
pub fn framed(list: &mut DrawList, cam: &cc_view::types::CamState, setup: &Setup) -> Frame {
	let shown = target_of(setup);
	let mut frame = Frame { drawn: shown, x: 0, y: 0, shown };
	if let (Some([fw, fh, ox, oy, vw, vh]), Projection::Perspective { fov_y_deg, aspect, near, far, zoom }) = (cam.view_offset, list.camera.projection.clone()) {
		if fw > 0.0 && fh > 0.0 && vw > 0.0 && vh > 0.0 {
			// target pixels per full-view unit
			let (sx, sy) = (shown.width as f64 / vw, shown.height as f64 / vh);
			// the centred window [l, fw - l] that holds [ox, ox + vw], its left edge l kept on the pixel grid of the cut
			let lx = ox.min(fw - ox - vw);
			let lx = ox - ((ox - lx) * sx).ceil() / sx;
			let ly = oy.min(fh - oy - vh);
			let ly = oy - ((oy - ly) * sy).ceil() / sy;
			let (bw, bh) = (fw - 2.0 * lx, fh - 2.0 * ly);
			let drawn = Target { width: (bw * sx).round().max(1.0) as u32, height: (bh * sy).round().max(1.0) as u32 };
			let half = (fov_y_deg as f64 * cc_doc::math::PI / 360.0).tan() * bh / fh;
			list.camera.projection = Projection::Perspective {
				fov_y_deg: (cc_doc::math::atan(half) * 360.0 / cc_doc::math::PI) as f32,
				aspect: (aspect as f64 * (bw / fw) / (bh / fh)) as f32,
				near,
				far,
				zoom,
			};
			frame = Frame { drawn, x: ((ox - lx) * sx).round() as u32, y: ((oy - ly) * sy).round() as u32, shown };
		}
	}
	frame
}

/// GL-order rows (bottom first) of a colour target into the page's picture: rows flipped, overlays laid on, the
/// shown window cut out.
pub fn finish(list: &DrawList, frame: Frame, mut rgba: Vec<u8>) -> Pixels {
	let t = frame.drawn;
	cc_gpu::measure::flip_rows(&mut rgba, t.width, t.height);
	let mut pixels = Pixels { width: t.width, height: t.height, rgba };
	cc_gpu::graph::overlays::compose(&mut pixels, list);
	cut(pixels, frame)
}

fn cut(pixels: Pixels, frame: Frame) -> Pixels {
	if frame.x == 0 && frame.y == 0 && frame.drawn.width == frame.shown.width && frame.drawn.height == frame.shown.height {
		return pixels;
	}
	let (w, h) = (frame.shown.width, frame.shown.height);
	let mut out = vec![0u8; (w * h * 4) as usize];
	for y in 0..h {
		let sy = y + frame.y;
		if sy >= pixels.height {
			break;
		}
		let n = w.min(pixels.width.saturating_sub(frame.x)) as usize * 4;
		let s = ((sy * pixels.width + frame.x) * 4) as usize;
		out[(y * w * 4) as usize..(y * w * 4) as usize + n].copy_from_slice(&pixels.rgba[s..s + n]);
	}
	Pixels { width: w, height: h, rgba: out }
}

/// What one paint gave: the picture, the binding's report and the programs the renderer drew around.
pub struct Painted {
	pub pixels: Pixels,
	pub report: Report,
	pub skipped: Vec<(String, u32)>,
}

impl Painted {
	/// The QA hook's record of a paint (no pixels).
	pub fn info(report: &Report, skipped: &[(String, u32)], target: Target) -> Value {
		Value::obj(vec![
			("sign", Value::str(SIGN)),
			("width", Value::Num(target.width as f64)),
			("height", Value::Num(target.height as f64)),
			("report", report.to_value()),
			("skipped", Value::Obj(skipped.iter().map(|(k, n)| (k.clone(), Value::Num(*n as f64))).collect())),
		])
	}
}

/// The session's picture, natively (the device waits for the read-back).
pub fn paint_native(renderer: &mut GpuRenderer, s: &Studio) -> Result<Painted, String> {
	let (list, report, frame) = session_list(s);
	let pixels = renderer.render(&list, frame.drawn, Output::Color).map_err(|e| e.0)?;
	Ok(Painted { pixels: cut(pixels, frame), report, skipped: renderer.skipped.clone() })
}
