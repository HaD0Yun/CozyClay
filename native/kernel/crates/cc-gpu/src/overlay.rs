//! Overlays and letterbox (frame::Overlay).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-capture.jsx` (an exported frame carries no editor furniture: the gizmo layer is off on the capture
//!   camera, so the final picture has no overlay; overlays are the viewport's)
//! - `frame.rs Overlay` (drawn after the look, in pixels or in the world, never tone mapped)
//!
//! Measured by: the view group's pictures. Overlays are drawn on the read-back picture (`composite`), in list order,
//! blended by their alpha; a world overlay's points projected by the list's camera. Text and images are the view
//! group's to hand over as fills or pictures (see port/picture-core.md).
use crate::frame::*;
use crate::order::{self, m64};

/// A point of an overlay in target pixels (x right, y down): a screen point as it is, a world point projected by the
/// camera (`None` behind it).
pub fn to_pixels(camera: &Camera, width: u32, height: u32, space: Space, p: Vec3) -> Option<[f32; 2]> {
	project(&view_projection(camera), width, height, space, p)
}

fn view_projection(camera: &Camera) -> Vec<f64> {
	order::mul(&order::projection_matrix(&camera.projection), &order::invert(&m64(&camera.world))).to_vec()
}

fn project(ps: &[f64], width: u32, height: u32, space: Space, p: Vec3) -> Option<[f32; 2]> {
	match space {
		Space::Screen => Some([p[0], p[1]]),
		Space::World => {
			let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
			let c: Vec<f64> = (0..4).map(|r| ps[r] * x + ps[4 + r] * y + ps[8 + r] * z + ps[12 + r]).collect();
			if c[3] <= 0.0 {
				return None;
			}
			Some([(((c[0] / c[3] + 1.0) / 2.0) * width as f64) as f32, (((1.0 - c[1] / c[3]) / 2.0) * height as f64) as f32])
		}
	}
}

/// The overlay primitives as triangles in target pixels (x right, y down), with their colours: each line a quad of its
/// width, each point a square of its size, each fill a fan. Text and images give no triangles (`graph/overlays.rs`
/// lays them on as pictures).
pub fn tessellate(overlays: &[Overlay], camera: &Camera, width: u32, height: u32) -> Vec<([[f32; 2]; 3], Rgba)> {
	let ps = view_projection(camera);
	let to_px = |space: Space, p: Vec3| project(&ps, width, height, space, p);
	let mut out = vec![];
	for o in overlays {
		match o {
			Overlay::Lines { space, points, color, width_px, .. } => {
				for pair in points.chunks_exact(2) {
					let (Some(a), Some(b)) = (to_px(*space, pair[0]), to_px(*space, pair[1])) else { continue };
					let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
					let l = (dx * dx + dy * dy).sqrt().max(1e-6);
					let (nx, ny) = (-dy / l * width_px * 0.5, dx / l * width_px * 0.5);
					let q = [[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]];
					out.push(([q[0], q[1], q[2]], *color));
					out.push(([q[0], q[2], q[3]], *color));
				}
			}
			Overlay::Points { space, points, color, size_px, .. } => {
				for p in points {
					let Some(c) = to_px(*space, *p) else { continue };
					let h = size_px * 0.5;
					let q = [[c[0] - h, c[1] - h], [c[0] + h, c[1] - h], [c[0] + h, c[1] + h], [c[0] - h, c[1] + h]];
					out.push(([q[0], q[1], q[2]], *color));
					out.push(([q[0], q[2], q[3]], *color));
				}
			}
			Overlay::Fill { space, points, color, .. } => {
				let px: Vec<[f32; 2]> = points.iter().filter_map(|p| to_px(*space, *p)).collect();
				for i in 1..px.len().saturating_sub(1) {
					out.push(([px[0], px[i], px[i + 1]], *color));
				}
			}
			Overlay::Text { .. } | Overlay::Image { .. } => {}
		}
	}
	out
}

/// Draws the overlays over `pixels` (RGBA8, rows top down): every triangle covering a pixel's centre, blended by its
/// alpha over what is there.
pub fn composite(pixels: &mut Pixels, overlays: &[Overlay], camera: &Camera) {
	let tris = tessellate(overlays, camera, pixels.width, pixels.height);
	let (w, h) = (pixels.width, pixels.height);
	raster(pixels, &tris, (w, h), (0, 0));
}

/// The pixels of a picture of `full` size a triangle covers the centres of, at most (min x, min y, max x, max y,
/// inclusive), clipped to the picture; none when empty.
pub fn triangle_box(t: &[[f32; 2]; 3], full: (u32, u32)) -> Option<[i64; 4]> {
	let (w, h) = (full.0 as i64, full.1 as i64);
	let min_x = t.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min).floor().max(0.0) as i64;
	let max_x = t.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max).ceil().min(w as f32 - 1.0) as i64;
	let min_y = t.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min).floor().max(0.0) as i64;
	let max_y = t.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max).ceil().min(h as f32 - 1.0) as i64;
	(min_x <= max_x && min_y <= max_y).then_some([min_x, min_y, max_x, max_y])
}

/// [`composite`]'s triangles (in the pixels of a picture of `full` size) drawn over `pixels`, a part of that picture
/// whose top left corner is `origin`.
pub fn raster(pixels: &mut Pixels, tris: &[([[f32; 2]; 3], Rgba)], full: (u32, u32), origin: (u32, u32)) {
	let (pw, ph) = (pixels.width as i64, pixels.height as i64);
	let (ox, oy) = (origin.0 as i64, origin.1 as i64);
	for (t, c) in tris {
		let Some([min_x, min_y, max_x, max_y]) = triangle_box(t, full) else { continue };
		let (min_x, min_y, max_x, max_y) = (min_x.max(ox), min_y.max(oy), max_x.min(ox + pw - 1), max_y.min(oy + ph - 1));
		let edge = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
		let area = edge(t[0], t[1], t[2]);
		if area == 0.0 {
			continue;
		}
		for y in min_y..=max_y {
			for x in min_x..=max_x {
				let p = [x as f32 + 0.5, y as f32 + 0.5];
				let (e0, e1, e2) = (edge(t[1], t[2], p) / area, edge(t[2], t[0], p) / area, edge(t[0], t[1], p) / area);
				if e0 < 0.0 || e1 < 0.0 || e2 < 0.0 {
					continue;
				}
				let i = (((y - oy) * pw + (x - ox)) * 4) as usize;
				for k in 0..3 {
					let dst = pixels.rgba[i + k] as f32 / 255.0;
					let src = crate::output::srgb_encode(c[k].clamp(0.0, 1.0));
					pixels.rgba[i + k] = ((src * c[3] + dst * (1.0 - c[3])) * 255.0).round().clamp(0.0, 255.0) as u8;
				}
				let da = pixels.rgba[i + 3] as f32 / 255.0;
				pixels.rgba[i + 3] = ((c[3] + da * (1.0 - c[3])) * 255.0).round().clamp(0.0, 255.0) as u8;
			}
		}
	}
}

/// The module check: the captures' lists carry no overlay (an exported frame has none: the capture camera's gizmo
/// layer is off), and a line overlay tessellates to two triangles.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let mut out = vec![];
	for (doc, name) in inputs.captures().into_iter().step_by(11) {
		let case = format!("{doc}/{name}");
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Some(dump) = cap.dump.as_ref() else { continue };
		let layers = dump.camera.num("layers").unwrap_or(0.0) as u32;
		out.push(if layers & (1 << crate::capture::GIZMO_LAYER) == 0 { CaseResult::same(case) } else { CaseResult::differs(case, format!("capture camera layers {layers} include the gizmo layer")) });
	}
	let cam = Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], projection: Projection::Perspective { fov_y_deg: 50.0, aspect: 1.0, near: 0.1, far: 10.0, zoom: 1.0 }, lens: None, frame_aspect: None };
	let t = tessellate(&[Overlay::Lines { space: Space::Screen, points: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], color: [1.0; 4], width_px: 2.0, depth_test: false, pick: PickId(0) }], &cam, 64, 64);
	out.push(if t.len() == 2 { CaseResult::same("one line, two triangles") } else { CaseResult::differs("one line, two triangles", format!("{}", t.len())) });
	out
}
