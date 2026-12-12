//! The annotated picture of the view Send attaches to a message with marks (src/context-chips.js
//! `captureAnnotatedImage`, registered by src/kernel/view-shadow.js). Port of the registrant the three.js stage had
//! (context-chip-tools.jsx `registerAnnotatedCapture`, deleted with the three.js mount) and of the marks it drew in
//! the scene for that render.
//!
//! The JS rendered the editor view, its marks in the scene (a mark of two or more points a line 3 px wide, 5 when its
//! chip is hovered, through its points lifted `LIFT`; a one-point mark a sphere of 0.05 m, 0.07 when hovered; both
//! drawn over everything), scaled the canvas to at most `MAX_WIDTH` pixels wide, and painted each mark's number in a
//! disc just above its anchor. Here the view is the kernel view's picture of the main pane as last painted (the
//! page's canvas), the marks are drawn into it through the same camera, then the picture is scaled and the numbers
//! painted on the CPU (tool_picture/canvas.rs).
//!
//! Changed (listed in the lane's handoff): the picture is the view as painted, so the editor furniture (gizmo, camera
//! bodies, paths) the JS hid for this one render shows; the line and the sphere are drawn as a 2D stroke with round
//! joins and a disc of the sphere's projected radius; the numbers are set in the bundled typeface (canvas.rs), not
//! the browser's `600 system-ui`; the scale is bilinear (the browser's `drawImage` smoothing is its own).

use crate::tool_picture::canvas::{paint, Align, Canvas, P};
use cc_doc::json::Value;
use cc_view::camera::three_math::{Matrix4, Vector3};

/// The marks' colour and the hovered mark's (context-chip-tools.jsx `COLOUR`, `HOT`).
pub const COLOUR: &str = "#f2a33a";
pub const HOT: &str = "#ff5a1f";
/// The number discs' outline and the numbers.
pub const INK: &str = "#1c1a17";
/// Marks ride just above what they lie on (m).
pub const LIFT: f64 = 0.015;
/// The picture's widest width (px).
pub const MAX_WIDTH: f64 = 1280.0;

/// One mark as the picture reads it: its number, its points (world metres), and the anchor a mark made off the stage
/// carries (`local.anchor`, a timeline note) when it has no point.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
	pub n: i64,
	pub points: Vec<[f64; 3]>,
	pub anchor: Option<[f64; 3]>,
}

/// The camera the view was drawn through: its world matrix and projection (three.js column order).
#[derive(Debug, Clone)]
pub struct View {
	pub inverse: Matrix4,
	pub projection: Matrix4,
}

impl View {
	pub fn new(world: [f64; 16], projection: [f64; 16]) -> View {
		View { inverse: Matrix4 { e: world }.invert(), projection: Matrix4 { e: projection } }
	}
	fn perspective(&self) -> bool {
		self.projection.e[11] == -1.0
	}
	/// `new Vector3(p).project(camera)`: to the camera's space, then through the projection (with the divide).
	pub fn project(&self, p: [f64; 3]) -> [f64; 3] {
		Vector3::from_arr(p).apply_matrix4(&self.inverse).apply_matrix4(&self.projection).to_arr()
	}
	fn eye(&self, p: [f64; 3]) -> [f64; 3] {
		Vector3::from_arr(p).apply_matrix4(&self.inverse).to_arr()
	}
	fn ndc_of_eye(&self, v: [f64; 3]) -> [f64; 3] {
		Vector3::from_arr(v).apply_matrix4(&self.projection).to_arr()
	}
}

/// A projected point in pixels of a `w` x `h` picture (rows top first).
fn pixel(ndc: [f64; 3], w: f64, h: f64) -> P {
	[((ndc[0] + 1.0) / 2.0) * w, ((1.0 - ndc[1]) / 2.0) * h]
}

/// LineMaterial's `trimSegment`: the end behind the camera moved to the near plane its projection gives.
fn trim(start: [f64; 3], end: [f64; 3], projection: &Matrix4) -> [f64; 3] {
	let (a, b) = (projection.e[10], projection.e[14]);
	let near = -0.5 * b / a;
	let alpha = (near - start[2]) / (end[2] - start[2]);
	[0, 1, 2].map(|i| start[i] + (end[i] - start[i]) * alpha)
}

/// One segment of a mark's line in pixels, cut where LineMaterial cuts it (perspective: an end behind the camera is
/// trimmed to the near plane); None when the whole segment is behind the camera.
fn segment(view: &View, a: [f64; 3], b: [f64; 3], w: f64, h: f64) -> Option<(P, P)> {
	let (mut s, mut e) = (view.eye(a), view.eye(b));
	if view.perspective() {
		if s[2] >= 0.0 && e[2] >= 0.0 {
			return None;
		}
		if s[2] < 0.0 && e[2] >= 0.0 {
			e = trim(s, e, &view.projection);
		} else if e[2] < 0.0 && s[2] >= 0.0 {
			s = trim(e, s, &view.projection);
		}
	}
	Some((pixel(view.ndc_of_eye(s), w, h), pixel(view.ndc_of_eye(e), w, h)))
}

fn lifted(p: [f64; 3]) -> [f64; 3] {
	[p[0], p[1] + LIFT, p[2]]
}

/// The marks drawn into the view's picture `canvas` (the editor view's pixels), as the scene showed them: lines
/// `3 * dpr` px wide (5 when hovered: drei's Line takes its width in CSS pixels), one-point marks as discs.
pub fn draw_marks(canvas: &mut Canvas, view: &View, marks: &[Mark], highlighted: Option<i64>, dpr: f64) {
	let (w, h) = (canvas.width as f64, canvas.height as f64);
	for mark in marks {
		let hot = Some(mark.n) == highlighted;
		let colour = paint(if hot { HOT } else { COLOUR });
		if mark.points.len() > 1 {
			let width = if hot { 5.0 } else { 3.0 } * dpr;
			for pair in mark.points.windows(2) {
				let Some((a, b)) = segment(view, lifted(pair[0]), lifted(pair[1]), w, h) else { continue };
				canvas.line(a, b, width, colour, &[]);
				// the line's round joins and ends
				canvas.fill_circle(a, width / 2.0, colour);
				canvas.fill_circle(b, width / 2.0, colour);
			}
		} else if let Some(&p) = mark.points.first() {
			let radius = if hot { 0.07 } else { 0.05 };
			let e = view.eye(lifted(p));
			let ndc = view.ndc_of_eye(e);
			if (view.perspective() && e[2] >= 0.0) || ndc[2] > 1.0 {
				continue;
			}
			// the sphere's radius on the picture: its size over the distance through the lens' focal scale
			let scale = view.projection.e[5] * h / 2.0;
			let r = if view.perspective() { radius * scale / -e[2] } else { radius * scale };
			canvas.fill_circle(pixel(ndc, w, h), r, colour);
		}
	}
}

/// `drawImage(source, 0, 0, w, h)` with smoothing: `src` (RGBA rows top first, `sw` x `sh`) sampled bilinearly at
/// each output pixel's centre.
pub fn scaled(src: &[u8], sw: u32, sh: u32, w: u32, h: u32) -> Vec<u8> {
	if (sw, sh) == (w, h) {
		return src.to_vec();
	}
	let mut out = vec![0u8; (w * h * 4) as usize];
	let (kx, ky) = (sw as f64 / w as f64, sh as f64 / h as f64);
	let at = |x: i64, y: i64, c: usize| -> f64 {
		let (x, y) = (x.clamp(0, sw as i64 - 1) as usize, y.clamp(0, sh as i64 - 1) as usize);
		src[(y * sw as usize + x) * 4 + c] as f64
	};
	for y in 0..h {
		let fy = (y as f64 + 0.5) * ky - 0.5;
		let (y0, ty) = (fy.floor() as i64, fy - fy.floor());
		for x in 0..w {
			let fx = (x as f64 + 0.5) * kx - 0.5;
			let (x0, tx) = (fx.floor() as i64, fx - fx.floor());
			for c in 0..4 {
				let top = at(x0, y0, c) * (1.0 - tx) + at(x0 + 1, y0, c) * tx;
				let bottom = at(x0, y0 + 1, c) * (1.0 - tx) + at(x0 + 1, y0 + 1, c) * tx;
				out[((y * w + x) * 4) as usize + c] = (top * (1.0 - ty) + bottom * ty).round().clamp(0.0, 255.0) as u8;
			}
		}
	}
	out
}

/// Each mark's number on the scaled picture: a disc `max(10, width / 90)` px across in COLOUR with a 2 px INK
/// outline, `radius * 1.4` above the mark's anchor (its first point, unlifted, or its `anchor`), the number in INK
/// at `round(radius * 1.2)` px; a mark whose anchor projects past the far plane (or behind the camera) has none.
pub fn draw_numbers(canvas: &mut Canvas, view: &View, marks: &[Mark]) {
	let (w, h) = (canvas.width as f64, canvas.height as f64);
	let radius = (w / 90.0).max(10.0);
	canvas.font_px = (radius * 1.2).round();
	for mark in marks {
		let Some(anchor) = mark.points.first().copied().or(mark.anchor) else { continue };
		let p = view.project(anchor);
		if p[2] > 1.0 {
			continue;
		}
		let [x, y] = pixel(p, w, h);
		let y = y - radius * 1.4;
		canvas.fill_circle([x, y], radius, paint(COLOUR));
		canvas.stroke_circle([x, y], radius, 2.0, paint(INK));
		canvas.fill_text(&mark.n.to_string(), x, y + 1.0, Align::Center, paint(INK));
	}
}

/// The annotated picture of `rgba` (the view as painted, `width` x `height`, rows top first): the marks drawn in,
/// scaled to at most MAX_WIDTH wide, the numbers painted on. Answers the RGBA rows top first and the size.
pub fn annotated(rgba: &[u8], width: u32, height: u32, view: &View, marks: &[Mark], highlighted: Option<i64>, dpr: f64) -> (Vec<u8>, u32, u32) {
	let mut source = Canvas::new(width, height, "#000");
	let n = source.rgba.len().min(rgba.len());
	source.rgba[..n].copy_from_slice(&rgba[..n]);
	draw_marks(&mut source, view, marks, highlighted, dpr);
	let scale = (MAX_WIDTH / width as f64).min(1.0);
	let (w, h) = (((width as f64) * scale).round().max(1.0) as u32, ((height as f64) * scale).round().max(1.0) as u32);
	let mut out = Canvas::new(w, h, "#000");
	out.rgba = scaled(&source.rgba, width, height, w, h);
	draw_numbers(&mut out, view, marks);
	(out.rgba, w, h)
}

fn matrix(v: Option<&Value>, key: &str) -> Result<[f64; 16], String> {
	let a = v.and_then(Value::as_arr).filter(|a| a.len() == 16).ok_or_else(|| format!("\"{key}\" must be 16 numbers"))?;
	Ok(std::array::from_fn(|i| a[i].as_f64().unwrap_or(f64::NAN)))
}

fn point(v: &Value) -> Option<[f64; 3]> {
	let a = v.as_arr().filter(|a| a.len() >= 3)?;
	Some([0, 1, 2].map(|i| a[i].as_f64().unwrap_or(f64::NAN)))
}

/// The request the page sends: `{ world, projection, dpr, highlighted, marks: [{ n, points: [[x, y, z]...], anchor }] }`.
pub fn request_of(request: &Value) -> Result<(View, Vec<Mark>, Option<i64>, f64), String> {
	let view = View::new(matrix(request.get("world"), "world")?, matrix(request.get("projection"), "projection")?);
	let marks = request
		.get("marks")
		.and_then(Value::as_arr)
		.map(|list| {
			list.iter()
				.map(|m| Mark {
					n: m.get("n").and_then(Value::as_f64).unwrap_or(0.0) as i64,
					points: m.get("points").and_then(Value::as_arr).map(|p| p.iter().filter_map(point).collect()).unwrap_or_default(),
					anchor: m.get("anchor").and_then(point),
				})
				.collect()
		})
		.unwrap_or_default();
	let highlighted = request.get("highlighted").and_then(Value::as_f64).map(|n| n as i64);
	let dpr = request.get("dpr").and_then(Value::as_f64).filter(|d| *d > 0.0).unwrap_or(1.0);
	Ok((view, marks, highlighted, dpr))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_view::camera::three_math::{perspective_projection, Quaternion};

	/// A camera at (0, 1, 5) looking down -Z, 50 degrees, aspect 2.
	fn view() -> View {
		let world = Matrix4::compose(Vector3::new(0.0, 1.0, 5.0), Quaternion::default(), Vector3::new(1.0, 1.0, 1.0));
		View::new(world.e, perspective_projection(50.0, 2.0, 0.1, 100.0, 1.0, None).e)
	}

	fn px(c: &Canvas, x: u32, y: u32) -> [u8; 4] {
		let i = ((y * c.width + x) * 4) as usize;
		[c.rgba[i], c.rgba[i + 1], c.rgba[i + 2], c.rgba[i + 3]]
	}

	#[test]
	fn project_is_three_vector3_project() {
		// the point the camera looks at, at its own height: the picture's centre
		let p = view().project([0.0, 1.0, 0.0]);
		assert!(p[0].abs() < 1e-12 && p[1].abs() < 1e-12 && p[2] > 0.0 && p[2] < 1.0);
		// behind the camera: past the far plane in z, as three answers it
		assert!(view().project([0.0, 1.0, 10.0])[2] > 1.0);
	}

	#[test]
	fn a_line_mark_is_drawn_through_its_lifted_points() {
		let mut c = Canvas::new(200, 100, "#000");
		let marks = [Mark { n: 1, points: vec![[-1.0, 1.0 - LIFT, 0.0], [1.0, 1.0 - LIFT, 0.0]], anchor: None }];
		draw_marks(&mut c, &view(), &marks, None, 1.0);
		// the line runs through the centre row, in COLOUR
		assert_eq!(px(&c, 100, 50)[..3], [0xf2, 0xa3, 0x3a]);
		assert_eq!(px(&c, 100, 40)[..3], [0, 0, 0]);
		// hovered: HOT
		let mut c = Canvas::new(200, 100, "#000");
		draw_marks(&mut c, &view(), &marks, Some(1), 1.0);
		assert_eq!(px(&c, 100, 50)[..3], [0xff, 0x5a, 0x1f]);
	}

	#[test]
	fn a_point_mark_is_a_disc_of_the_spheres_size() {
		let mut c = Canvas::new(200, 100, "#000");
		draw_marks(&mut c, &view(), &[Mark { n: 2, points: vec![[0.0, 1.0 - LIFT, 4.5]], anchor: None }], None, 1.0);
		// 0.05 m at 0.5 m through a 50 degree lens on 100 px: about 10.7 px
		let r = 0.05 * (1.0 / (25f64.to_radians()).tan()) * 50.0 / 0.5;
		assert!((r - 10.72).abs() < 0.01);
		assert_eq!(px(&c, 100, 50)[..3], [0xf2, 0xa3, 0x3a]);
		assert_eq!(px(&c, 100, 59)[..3], [0xf2, 0xa3, 0x3a]);
		assert_eq!(px(&c, 100, 62)[..3], [0, 0, 0]);
		// hovered: 0.07 m, about 15 px
		let mut c = Canvas::new(200, 100, "#000");
		draw_marks(&mut c, &view(), &[Mark { n: 2, points: vec![[0.0, 1.0 - LIFT, 4.5]], anchor: None }], Some(2), 1.0);
		assert_eq!(px(&c, 100, 63)[..3], [0xff, 0x5a, 0x1f]);
	}

	#[test]
	fn a_segment_behind_the_camera_is_trimmed_or_dropped() {
		let v = view();
		assert!(segment(&v, [0.0, 1.0, 6.0], [1.0, 1.0, 7.0], 200.0, 100.0).is_none());
		let (a, b) = segment(&v, [0.0, 1.0, 0.0], [0.0, 1.0, 9.0], 200.0, 100.0).unwrap();
		assert!(a[0].is_finite() && b[0].is_finite() && b[1].is_finite());
	}

	#[test]
	fn the_picture_is_scaled_to_1280_and_numbered() {
		let (w, h) = (2560u32, 1280u32);
		let rgba = vec![40u8; (w * h * 4) as usize];
		let marks = [Mark { n: 3, points: vec![], anchor: Some([0.0, 1.0, 0.0]) }];
		let (out, ow, oh) = annotated(&rgba, w, h, &view(), &marks, None, 1.0);
		assert_eq!((ow, oh), (1280, 640));
		assert_eq!(out.len(), (ow * oh * 4) as usize);
		// the disc: radius max(10, 1280 / 90) = 14.2, centred 1.4 radii above the anchor (the picture's centre)
		let at = |x: u32, y: u32| out[((y * ow + x) * 4) as usize..((y * ow + x) * 4) as usize + 3].to_vec();
		let r = 1280.0 / 90.0;
		let y = (320.0 - r * 1.4) as u32;
		assert_eq!(at(640 + 8, y), vec![0xf2, 0xa3, 0x3a]);
		// away from it, the scaled source
		assert_eq!(at(100, 100), vec![40, 40, 40]);
	}

	#[test]
	fn scaled_halves_by_averaging() {
		// 2 x 1: black and white -> 1 x 1 grey
		let src = [0, 0, 0, 255, 255, 255, 255, 255];
		assert_eq!(scaled(&src, 2, 1, 1, 1), vec![128, 128, 128, 255]);
	}

	#[test]
	fn the_request_is_read() {
		let req = cc_doc::json::parse(&format!(
			"{{\"world\":{:?},\"projection\":{:?},\"dpr\":2,\"highlighted\":1,\"marks\":[{{\"n\":1,\"points\":[[0,1,0],[1,1,0]],\"anchor\":null}},{{\"n\":2,\"points\":[],\"anchor\":[0,0,0]}}]}}",
			Matrix4::identity().e,
			Matrix4::identity().e
		))
		.unwrap();
		let (_, marks, hot, dpr) = request_of(&req).unwrap();
		assert_eq!(marks.len(), 2);
		assert_eq!(marks[0].points.len(), 2);
		assert_eq!(marks[1].anchor, Some([0.0, 0.0, 0.0]));
		assert_eq!((hot, dpr), (Some(1), 2.0));
		assert!(request_of(&cc_doc::json::parse("{}").unwrap()).is_err());
	}
}
