//! src/lowvis/pi/render.mjs (271 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_render
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): VIEWS.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::figure::figure_parts;
use crate::pi::instances::jsx::*;
use crate::pi::outline::{joint_points_r, prop_edges_r};
use cc_motion::math::{q_mul, q_rotate, sqrt, tan, Q, V3};

const FOV: f64 = 26.0;
/// A view: (name, dir, up).
pub const VIEWS: [(&str, V3, V3); 4] = [("three", [0.62, 0.5, 1.0], [0.0, 1.0, 0.0]), ("front", [0.0, 0.06, 1.0], [0.0, 1.0, 0.0]), ("side", [1.0, 0.06, 0.0], [0.0, 1.0, 0.0]), ("top", [0.0, 1.0, 0.0], [0.0, 0.0, -1.0])];
pub fn view_of(name: &JsVal) -> Option<(&'static str, V3, V3)> {
	match name {
		JsVal::Str(t) => VIEWS.iter().find(|v| v.0 == t).copied(),
		_ => None,
	}
}
const BACKGROUND: [f64; 3] = [232.0, 229.0, 223.0];
const FLOOR: [f64; 3] = [199.0, 201.0, 202.0];
const GRID: [f64; 3] = [146.0, 150.0, 153.0];
const GREY: [f64; 3] = [194.0, 198.0, 200.0];
const CAST: [[f64; 3]; 4] = [[143.0, 168.0, 194.0], [169.0, 191.0, 152.0], [199.0, 154.0, 166.0], [201.0, 183.0, 164.0]];
const PROP: [f64; 3] = [176.0, 170.0, 160.0];
const SS: f64 = 2.0;
const GAP: usize = 4;
const NEAR: f64 = 0.05;
const CORNERS: [[f64; 3]; 8] = [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]];
const FACES: [([usize; 4], V3); 6] = [([1, 2, 6, 5], [1.0, 0.0, 0.0]), ([0, 4, 7, 3], [-1.0, 0.0, 0.0]), ([3, 7, 6, 2], [0.0, 1.0, 0.0]), ([0, 1, 5, 4], [0.0, -1.0, 0.0]), ([4, 5, 6, 7], [0.0, 0.0, 1.0]), ([0, 3, 2, 1], [0.0, 0.0, -1.0])];

fn norm(v: V3) -> V3 {
	let l = hypot(&v);
	let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	[v[0] / l, v[1] / l, v[2] / l]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn light() -> V3 {
	norm([-0.45, 1.0, 0.55])
}
/// A JS number stored in a Uint8Array.
pub fn u8js(x: f64) -> u8 {
	if !x.is_finite() {
		return 0;
	}
	let t = x.trunc();
	(t.rem_euclid(256.0)) as u8
}
/// A camera that frames a set of points.
#[derive(Clone, Copy, Debug)]
pub struct Cam {
	pub dir: V3,
	pub right: V3,
	pub up: V3,
	pub tx: f64,
	pub ty: f64,
	pub d: f64,
	pub cx: f64,
	pub cy: f64,
}
fn fit_camera(points: &[f64], dir0: V3, up0: V3, aspect: f64, pad: f64) -> Cam {
	let dir = norm(dir0);
	let right = norm(cross(up0, dir));
	let up = cross(dir, right);
	let ty = tan(FOV * std::f64::consts::PI / 360.0);
	let tx = ty * aspect;
	let (mut xa, mut xb, mut ya, mut yb) = (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
	let mut i = 0;
	while i + 2 < points.len() + 2 && i < points.len() {
		let v = [points[i], points.get(i + 1).copied().unwrap_or(f64::NAN), points.get(i + 2).copied().unwrap_or(f64::NAN)];
		let (x, y, z) = (dot(v, right), dot(v, up), dot(v, dir) + pad);
		xa = max_of(&[xa, x + pad + z * tx]);
		xb = max_of(&[xb, -x + pad + z * tx]);
		ya = max_of(&[ya, y + pad + z * ty]);
		yb = max_of(&[yb, -y + pad + z * ty]);
		i += 3;
	}
	Cam { dir, right, up, tx, ty, d: max_of(&[(xa + xb) / (2.0 * tx), (ya + yb) / (2.0 * ty)]) * 1.03, cx: (xa - xb) / 2.0, cy: (ya - yb) / 2.0 }
}
fn prop_at(p: &JsVal, f: usize) -> (V3, Q) {
	let (pos, quat) = (get(p, "pos"), get(p, "quat"));
	let k = if alen(&pos) == 3 { 0 } else { f };
	([at_n(&pos, k * 3), at_n(&pos, k * 3 + 1), at_n(&pos, k * 3 + 2)], [at_n(&quat, k * 4), at_n(&quat, k * 4 + 1), at_n(&quat, k * 4 + 2), at_n(&quat, k * 4 + 3)])
}
fn is_focus_obj(e: &JsVal) -> bool {
	matches!(e, JsVal::Obj(_) | JsVal::Arr(_) | JsVal::Null | JsVal::Map(_) | JsVal::Set(_) | JsVal::Typed(..))
}
/// framePoints(clip, frames, focus).
fn frame_points(clip: &JsVal, frames: &[f64], focus: &[JsVal]) -> Vec<f64> {
	let mut pts: Vec<f64> = Vec::new();
	let all = focus.is_empty();
	let want = |id: &JsVal| all || includes(focus, id);
	if !all {
		pts.extend(joint_points_r(clip, frames, focus));
	}
	let ff = num(&get(clip, "frameCount"));
	let fs: Vec<f64> = if all { (0..(ff / 2.0).ceil().max(0.0) as usize).map(|k| (k * 2) as f64).collect() } else { frames.to_vec() };
	for c in items(&get(clip, "characters")) {
		if !want(&get(&c, "id")) {
			continue;
		}
		let pos = get(&c, "pos");
		for &f in &fs {
			let o = f as usize * 51;
			for jn in 0..17 {
				pts.extend([at_n(&pos, o + jn * 3), at_n(&pos, o + jn * 3 + 1), at_n(&pos, o + jn * 3 + 2)]);
			}
			pts.extend([at_n(&pos, o), 0.0, at_n(&pos, o + 2)]);
		}
	}
	for p in items(&get(clip, "props")) {
		if !want(&get(&p, "id")) {
			continue;
		}
		let size = get(&p, "size");
		let r = max_of(&[0.02, hypot(&items(&size).iter().map(num).collect::<Vec<_>>()) / 2.0 - 0.25]);
		let list: Vec<f64> = if alen(&get(&p, "pos")) == 3 { vec![0.0] } else { fs.clone() };
		for f in list {
			let (c, _) = prop_at(&p, f as usize);
			for k in 0..8 {
				pts.push(c[0] + if k & 1 != 0 { r } else { -r });
				pts.push(max_of(&[0.0, c[1] + if k & 2 != 0 { r } else { -r }]));
				pts.push(c[2] + if k & 4 != 0 { r } else { -r });
			}
		}
	}
	for l in items(&get(clip, "lines")) {
		if !want(&get(&l, "id")) {
			continue;
		}
		let seg = num(&get(&l, "segments"));
		let points = get(&l, "points");
		for &f in &fs {
			let mut i = 0.0;
			while i <= seg {
				let o = ((f * (seg + 1.0) + i) * 3.0) as usize;
				pts.extend([at_n(&points, o), at_n(&points, o + 1), at_n(&points, o + 2)]);
				i += 4.0;
			}
		}
	}
	if pts.is_empty() {
		pts.extend([-1.0, 0.0, -1.0, 1.0, 0.0, 1.0, 0.0, 1.8, 0.0]);
	}
	pts
}
/// One cell's buffers.
pub struct Cell {
	pub w: usize,
	pub h: usize,
	pub rgb: Vec<u8>,
	pub zb: Vec<f32>,
	pub ids: Vec<u16>,
	pub mask: Vec<u8>,
	pub cam: Cam,
}
/// Scanline fill of a convex polygon of screen points [x, y, 1 / depth]: paint(index, 1/depth) per covered pixel.
pub fn fill(w: usize, h: usize, pts: &[[f64; 3]], paint: &mut dyn FnMut(usize, f64)) {
	let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
	for p in pts {
		y0 = min_of(&[y0, p[1]]);
		y1 = max_of(&[y1, p[1]]);
	}
	let ya = max_of(&[0.0, (y0 - 0.5).ceil()]);
	let yb = min_of(&[h as f64 - 1.0, (y1 - 0.5).floor()]);
	let mut y = ya;
	while y <= yb {
		let yc = y + 0.5;
		let (mut xl, mut xr, mut wl, mut wr) = (f64::INFINITY, f64::NEG_INFINITY, 0.0, 0.0);
		for i in 0..pts.len() {
			let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
			if (a[1] <= yc) == (b[1] <= yc) {
				continue;
			}
			let t = (yc - a[1]) / (b[1] - a[1]);
			let x = a[0] + t * (b[0] - a[0]);
			let wv = a[2] + t * (b[2] - a[2]);
			if x < xl {
				xl = x;
				wl = wv;
			}
			if x > xr {
				xr = x;
				wr = wv;
			}
		}
		if xl > xr {
			y += 1.0;
			continue;
		}
		let xa = max_of(&[0.0, (xl - 0.5).ceil()]);
		let xb = min_of(&[w as f64 - 1.0, (xr - 0.5).floor()]);
		let dw = if xr > xl { (wr - wl) / (xr - xl) } else { 0.0 };
		let mut x = xa;
		let mut i = y * w as f64 + xa;
		while x <= xb {
			paint(i as usize, wl + (x + 0.5 - xl) * dw);
			x += 1.0;
			i += 1.0;
		}
		y += 1.0;
	}
}
/// set(i, c): a pixel's colour as the Uint8Array stores it.
pub fn set_px(rgb: &mut [u8], i: usize, c: [f64; 3]) {
	rgb[i * 3] = u8js(c[0]);
	rgb[i * 3 + 1] = u8js(c[1]);
	rgb[i * 3 + 2] = u8js(c[2]);
}
impl Cell {
	fn new(w: usize, h: usize, cam: Cam) -> Cell {
		Cell { w, h, rgb: vec![0; w * h * 3], zb: vec![0.0; w * h], ids: vec![0; w * h], mask: vec![0; w * h], cam }
	}
	pub fn to_cam(&self, v: V3) -> V3 {
		let c = &self.cam;
		[dot(v, c.right) - c.cx, dot(v, c.up) - c.cy, c.d - dot(v, c.dir)]
	}
	pub fn to_screen(&self, c: V3) -> [f64; 3] {
		let cam = &self.cam;
		[(0.5 + 0.5 * c[0] / (c[2] * cam.tx)) * self.w as f64, (0.5 - 0.5 * c[1] / (c[2] * cam.ty)) * self.h as f64, 1.0 / c[2]]
	}
	pub fn project(&self, v: V3) -> Option<[f64; 3]> {
		let c = self.to_cam(v);
		if c[2] > NEAR {
			Some(self.to_screen(c))
		} else {
			None
		}
	}
	fn solid(&mut self, pts: &[[f64; 3]], color: [f64; 3], id: usize) {
		let (w, h) = (self.w, self.h);
		let (zb, ids, rgb) = (&mut self.zb, &mut self.ids, &mut self.rgb);
		fill(w, h, pts, &mut |i, wv| {
			if wv > zb[i] as f64 {
				zb[i] = wv as f32;
				ids[i] = (id % 65536) as u16;
				set_px(rgb, i, color);
			}
		});
	}
	fn flat(&mut self, world: &[V3], color: [f64; 3]) {
		let cs: Vec<V3> = world.iter().map(|v| self.to_cam(*v)).collect();
		let mut out: Vec<V3> = Vec::new();
		for i in 0..cs.len() {
			let (a, b) = (cs[i], cs[(i + 1) % cs.len()]);
			if a[2] > NEAR {
				out.push(a);
			}
			if (a[2] > NEAR) != (b[2] > NEAR) {
				let t = (NEAR - a[2]) / (b[2] - a[2]);
				out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), NEAR]);
			}
		}
		if out.len() >= 3 {
			let pts: Vec<[f64; 3]> = out.iter().map(|c| self.to_screen(*c)).collect();
			let (w, h) = (self.w, self.h);
			let rgb = &mut self.rgb;
			fill(w, h, &pts, &mut |i, _| set_px(rgb, i, color));
		}
	}
	fn line(&mut self, a: V3, b: V3, color: [f64; 3], width: f64) {
		let (mut ca, mut cb) = (self.to_cam(a), self.to_cam(b));
		if ca[2] <= NEAR && cb[2] <= NEAR {
			return;
		}
		if ca[2] <= NEAR {
			std::mem::swap(&mut ca, &mut cb);
		}
		if cb[2] <= NEAR {
			let t = (NEAR - ca[2]) / (cb[2] - ca[2]);
			cb = [ca[0] + t * (cb[0] - ca[0]), ca[1] + t * (cb[1] - ca[1]), NEAR];
		}
		let (p, q) = (self.to_screen(ca), self.to_screen(cb));
		let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
		let l = hypot(&[dx, dy]);
		if l < 1e-6 || l > 1e5 {
			return;
		}
		let (nx, ny) = (-dy / l * width / 2.0, dx / l * width / 2.0);
		let pts = [[p[0] + nx, p[1] + ny, 0.0], [q[0] + nx, q[1] + ny, 0.0], [q[0] - nx, q[1] - ny, 0.0], [p[0] - nx, p[1] - ny, 0.0]];
		let (w, h) = (self.w, self.h);
		let rgb = &mut self.rgb;
		fill(w, h, &pts, &mut |i, _| set_px(rgb, i, color));
	}
}
fn shade(nv: V3) -> f64 {
	0.6 + 0.16 * (0.5 + 0.5 * nv[1]) + 0.3 * max_of(&[0.0, dot(nv, light())])
}
fn tint(c: [f64; 3], k: f64) -> [f64; 3] {
	[min_of(&[255.0, c[0] * k]), min_of(&[255.0, c[1] * k]), min_of(&[255.0, c[2] * k])]
}
/// A box or ball of a frame.
#[derive(Clone, Debug)]
pub struct Item {
	pub c: V3,
	pub q: Q,
	pub size: V3,
	pub color: [f64; 3],
	pub ball: bool,
	pub prop: bool,
}
/// parseInt(text, 16) of two characters (NaN where none is a hex digit).
fn hex2(t: &str) -> f64 {
	let mut v: Option<f64> = None;
	for c in t.chars() {
		match c.to_digit(16) {
			Some(d) => v = Some(v.unwrap_or(0.0) * 16.0 + d as f64),
			None => break,
		}
	}
	v.unwrap_or(f64::NAN)
}
/// lineBoxes(l, f, min) of studio/line-objects.js: told-answer's port when it is in, else the same computation here.
fn line_boxes(l: &JsVal, f: usize, min: f64) -> Vec<(V3, Q, V3)> {
	let theirs = std::panic::catch_unwind(|| crate::studio::line_objects::line_boxes(l, &n(f as f64), &n(min)));
	if let Ok(Ok(v)) = theirs {
		return items(&v).iter().map(|b| (jsv::vec3(&get(b, "c")), jsv::quat(&get(b, "q")), jsv::vec3(&get(b, "size")))).collect();
	}
	let mut out = Vec::new();
	let t = max_of(&[min, fnum(l, "thick")]);
	let seg = num(&get(l, "segments"));
	let points = get(l, "points");
	let o = (f as f64 * (seg + 1.0) * 3.0) as usize;
	let p = |i: usize| [at_n(&points, o + i * 3), at_n(&points, o + i * 3 + 1), at_n(&points, o + i * 3 + 2)];
	let mut i = 0usize;
	while (i as f64) < seg {
		let (a, b) = (p(i), p(i + 1));
		let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
		let nn = hypot(&d);
		let nn = if nn == 0.0 || nn.is_nan() { 1.0 } else { nn };
		let x = d.map(|v| v / nn);
		let w = 1.0 + x[0];
		let h = hypot(&[x[2], x[1], w]);
		let h = if h == 0.0 || h.is_nan() { 1.0 } else { h };
		out.push(([0, 1, 2].map(|k| (a[k] + b[k]) / 2.0), if w < 1e-6 { [0.0, 0.0, 1.0, 0.0] } else { [0.0, -x[2] / h, x[1] / h, w / h] }, [nn + t, t, t]));
		i += 1;
	}
	out
}
/// sceneAt(clip, f).
fn scene_at(clip: &JsVal, f: usize) -> Vec<Item> {
	let mut list = Vec::new();
	for (nn, ch) in items(&get(clip, "characters")).iter().enumerate() {
		let tintv = get(ch, "tint");
		let base = if truthy(&tintv) {
			let t: Vec<char> = text(&tintv).chars().collect();
			let sl = |a: usize| t.get(a..(a + 2).min(t.len())).map(|x| x.iter().collect::<String>()).unwrap_or_default();
			[hex2(&sl(1)), hex2(&sl(3)), hex2(&sl(5))]
		} else if nn > 0 {
			CAST[(nn - 1) % 4]
		} else {
			GREY
		};
		let o = f * 17;
		let sc = num_or(&get(ch, "scale"), 1.0);
		let (pos, quat) = (get(ch, "pos"), get(ch, "quat"));
		for part in figure_parts() {
			let (i, k) = ((o + part.joint) * 3, (o + part.joint) * 4);
			let q = [at_n(&quat, k), at_n(&quat, k + 1), at_n(&quat, k + 2), at_n(&quat, k + 3)];
			let d = q_rotate(q, part.off);
			list.push(Item { c: [at_n(&pos, i) + d[0] * sc, at_n(&pos, i + 1) + d[1] * sc, at_n(&pos, i + 2) + d[2] * sc], q: q_mul(q, part.q), size: if sc == 1.0 { part.size } else { part.size.map(|v| v * sc) }, color: tint(base, if part.dark { 0.42 } else if part.right { 0.72 } else { 1.0 }), ball: false, prop: false });
		}
	}
	for p in items(&get(clip, "props")) {
		if same(&jsv::at(&get(&p, "shown"), f), &n(0.0)) {
			continue;
		}
		let (c, q) = prop_at(&p, f);
		list.push(Item { c, q, size: jsv::vec3(&get(&p, "size")), color: PROP, ball: same(&get(&p, "shape"), &s("sphere")), prop: true });
	}
	for l in items(&get(clip, "lines")) {
		if same(&jsv::at(&get(&l, "shown"), f), &n(0.0)) {
			continue;
		}
		for (c, q, size) in line_boxes(&l, f, 0.02) {
			list.push(Item { c, q, size, color: PROP, ball: false, prop: true });
		}
	}
	list
}
/// Convex hull of screen points (monotone chain).
fn hull(pts: &[[f64; 3]]) -> Vec<[f64; 3]> {
	let mut p = pts.to_vec();
	sort_by(&mut p, |a, b| {
		let d = a[0] - b[0];
		if d != 0.0 && !d.is_nan() {
			d
		} else {
			a[1] - b[1]
		}
	});
	let turn = |o: [f64; 3], a: [f64; 3], b: [f64; 3]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
	let half = |list: &[[f64; 3]]| {
		let mut h: Vec<[f64; 3]> = Vec::new();
		for q in list {
			while h.len() >= 2 && turn(h[h.len() - 2], h[h.len() - 1], *q) <= 0.0 {
				h.pop();
			}
			h.push(*q);
		}
		h.pop();
		h
	};
	let mut out = half(&p);
	p.reverse();
	out.extend(half(&p));
	out
}
fn draw_cell(cell: &mut Cell, clip: &JsVal, f: usize, bounds: [f64; 4], outline: bool) {
	let (w, h) = (cell.w, cell.h);
	for i in 0..w * h {
		cell.rgb[i * 3] = BACKGROUND[0] as u8;
		cell.rgb[i * 3 + 1] = BACKGROUND[1] as u8;
		cell.rgb[i * 3 + 2] = BACKGROUND[2] as u8;
	}
	cell.zb.iter_mut().for_each(|x| *x = 0.0);
	cell.ids.iter_mut().for_each(|x| *x = 0);
	cell.mask.iter_mut().for_each(|x| *x = 0);
	let [x0, x1, z0, z1] = bounds;
	cell.flat(&[[x0 - 40.0, 0.0, z0 - 40.0], [x1 + 40.0, 0.0, z0 - 40.0], [x1 + 40.0, 0.0, z1 + 40.0], [x0 - 40.0, 0.0, z1 + 40.0]], FLOOR);
	let mut x = x0;
	while x <= x1 {
		cell.line([x, 0.0, z0], [x, 0.0, z1], GRID, SS);
		x += 1.0;
	}
	let mut z = z0;
	while z <= z1 {
		cell.line([x0, 0.0, z], [x1, 0.0, z], GRID, SS);
		z += 1.0;
	}
	let items_ = scene_at(clip, f);
	let lt = light();
	for it in &items_ {
		let mut pts: Vec<[f64; 3]> = Vec::new();
		for k in CORNERS.iter() {
			let v = q_rotate(it.q, [k[0] * it.size[0] / 2.0, k[1] * it.size[1] / 2.0, k[2] * it.size[2] / 2.0]);
			let y = max_of(&[0.0, it.c[1] + v[1]]);
			if let Some(sp) = cell.project([it.c[0] + v[0] - lt[0] * y / lt[1], 0.0, it.c[2] + v[2] - lt[2] * y / lt[1]]) {
				pts.push(sp);
			}
		}
		if pts.len() >= 3 {
			let hl = hull(&pts);
			let mask = &mut cell.mask;
			fill(w, h, &hl, &mut |i, _| mask[i] = 1);
		}
	}
	for i in 0..w * h {
		if cell.mask[i] != 0 {
			for k in 0..3 {
				cell.rgb[i * 3 + k] = u8js(cell.rgb[i * 3 + k] as f64 * 0.84);
			}
		}
	}
	cell.line([0.0, 0.004, 0.0], [0.5, 0.004, 0.0], [200.0, 60.0, 50.0], SS * 2.0);
	cell.line([0.0, 0.004, 0.0], [0.0, 0.004, 0.5], [50.0, 90.0, 200.0], SS * 2.0);
	let cam = cell.cam;
	let eye: V3 = [0, 1, 2].map(|k| cam.right[k] * cam.cx + cam.up[k] * cam.cy + cam.dir[k] * cam.d);
	for (nn, it) in items_.iter().enumerate() {
		let id = nn + 1;
		if outline && it.prop {
			continue;
		}
		if it.ball {
			let c = cell.to_cam(it.c);
			let r = it.size[0] / 2.0;
			if c[2] - r <= NEAR {
				continue;
			}
			let sx = (0.5 + 0.5 * c[0] / (c[2] * cam.tx)) * w as f64;
			let sy = (0.5 - 0.5 * c[1] / (c[2] * cam.ty)) * h as f64;
			let sr = r / (c[2] * cam.tx) * w as f64 / 2.0;
			let mut y = max_of(&[0.0, (sy - sr).floor()]);
			let ye = min_of(&[h as f64 - 1.0, (sy + sr).ceil()]);
			while y <= ye {
				let mut x = max_of(&[0.0, (sx - sr).floor()]);
				let xe = min_of(&[w as f64 - 1.0, (sx + sr).ceil()]);
				while x <= xe {
					let u = (x + 0.5 - sx) / sr;
					let v = -(y + 0.5 - sy) / sr;
					let d2 = u * u + v * v;
					if d2 > 1.0 {
						x += 1.0;
						continue;
					}
					let nz = sqrt(1.0 - d2);
					let wv = 1.0 / (c[2] - nz * r);
					let i = (y * w as f64 + x) as usize;
					if wv <= cell.zb[i] as f64 {
						x += 1.0;
						continue;
					}
					let nw: V3 = [0, 1, 2].map(|k| cam.right[k] * u + cam.up[k] * v + cam.dir[k] * nz);
					cell.zb[i] = wv as f32;
					cell.ids[i] = (id % 65536) as u16;
					set_px(&mut cell.rgb, i, tint(it.color, shade(nw)));
					x += 1.0;
				}
				y += 1.0;
			}
			continue;
		}
		let world: Vec<V3> = CORNERS.iter().map(|k| {
			let v = q_rotate(it.q, [k[0] * it.size[0] / 2.0, k[1] * it.size[1] / 2.0, k[2] * it.size[2] / 2.0]);
			[it.c[0] + v[0], it.c[1] + v[1], it.c[2] + v[2]]
		}).collect();
		let screen: Vec<Option<[f64; 3]>> = world.iter().map(|v| cell.project(*v)).collect();
		if screen.iter().any(|x| x.is_none()) {
			continue;
		}
		for (corners, normal) in FACES.iter() {
			let nv = q_rotate(it.q, *normal);
			let a = world[corners[0]];
			if dot(nv, [eye[0] - a[0], eye[1] - a[1], eye[2] - a[2]]) <= 0.0 {
				continue;
			}
			let pts: Vec<[f64; 3]> = corners.iter().map(|k| screen[*k].unwrap()).collect();
			cell.solid(&pts, tint(it.color, shade(nv)), id);
		}
	}
	for y in 0..h.saturating_sub(1) {
		for x in 0..w.saturating_sub(1) {
			let i = y * w + x;
			if cell.ids[i] == cell.ids[i + 1] && cell.ids[i] == cell.ids[i + w] {
				continue;
			}
			for k in 0..3 {
				cell.rgb[i * 3 + k] = u8js(cell.rgb[i * 3 + k] as f64 * 0.38);
			}
		}
	}
	if outline {
		for it in items_.iter().filter(|it| it.prop) {
			prop_edges_r(cell, &cam, it, tint(it.color, 0.45), SS * 1.5);
		}
	}
}

// ---- the label font (src/motion-v4/render/font.js) ----
const FONT_JS: &str = include_str!("../../../../../../src/motion-v4/render/font.js");
fn glyphs() -> &'static Vec<(char, [u32; 7])> {
	static G: std::sync::OnceLock<Vec<(char, [u32; 7])>> = std::sync::OnceLock::new();
	G.get_or_init(|| {
		let at = FONT_JS.find("const FONT = \"").map(|i| i + "const FONT = \"".len()).unwrap_or(0);
		let end = FONT_JS[at..].find('"').map(|i| i + at).unwrap_or(at);
		let f: Vec<char> = FONT_JS[at..end].chars().collect();
		let mut out: Vec<(char, [u32; 7])> = Vec::new();
		let mut i = 0;
		while i < f.len() {
			let mut rows = [0u32; 7];
			for r in 0..7 {
				rows[r] = f.get(i + 1 + r).and_then(|c| c.to_digit(32)).unwrap_or(0);
			}
			match out.iter_mut().find(|x| x.0 == f[i]) {
				Some(e) => e.1 = rows,
				None => out.push((f[i], rows)),
			}
			i += 8;
		}
		out
	})
}
/// paintLabel(data, width, height, x, y, text, { scale: 2, pad: 3, bottomUp: false }).
fn paint_label(data: &mut [u8], width: usize, height: usize, x: i64, y: i64, label: &str) {
	let (scale, pad) = (2i64, 3i64);
	let alpha = 0.72;
	let chars: Vec<char> = label.chars().collect();
	let w0 = pad * 2 + (chars.len() as i64 * 6 - 1).max(0) * scale;
	let h0 = pad * 2 + 7 * scale;
	let (x0, y0, x1, y1) = (x.max(0), y.max(0), (width as i64).min(x + w0), (height as i64).min(y + h0));
	let mut put = |px: i64, py: i64, rgb: [f64; 3], a: f64| {
		if px < x0 || py < y0 || px >= x1 || py >= y1 {
			return;
		}
		let i = ((py as usize) * width + px as usize) * 4;
		for k in 0..3 {
			let d = data[i + k] as f64;
			data[i + k] = u8js(round(d + (rgb[k] - d) * a));
		}
		data[i + 3] = 255;
	};
	for py in y0..y1 {
		for px in x0..x1 {
			put(px, py, [16.0, 16.0, 16.0], alpha);
		}
	}
	const UNKNOWN: [u32; 7] = [31, 17, 17, 17, 17, 17, 31];
	for (nn, ch) in chars.iter().enumerate() {
		let rows = glyphs().iter().find(|g| g.0 == *ch).map(|g| g.1).unwrap_or(UNKNOWN);
		for r in 0..7 {
			for c in 0..5 {
				if rows[r] & (16 >> c) == 0 {
					continue;
				}
				let gx = x + pad + (nn as i64 * 6 + c as i64) * scale;
				let gy = y + pad + r as i64 * scale;
				for sy in 0..scale {
					for sx in 0..scale {
						put(gx + sx, gy + sy, [255.0, 255.0, 255.0], 1.0);
					}
				}
			}
		}
	}
}

/// A drawn sheet: its RGBA pixels and what it shows.
#[derive(Clone, Debug)]
pub struct Sheet {
	pub rgba: Vec<u8>,
	pub width: usize,
	pub height: usize,
	pub frames: Vec<f64>,
	pub view: String,
	pub figure_px: f64,
	pub ms: f64,
}
/// The options of drawSheet.
#[derive(Clone, Debug, Default)]
pub struct Options {
	pub frames: Option<Vec<f64>>,
	pub view: JsVal,
	pub focus: Option<Vec<JsVal>>,
	pub cols: Option<usize>,
	pub label: Option<String>,
	pub outline: bool,
}
/// drawSheet(clip, options).
pub fn draw_sheet_r(clip: &JsVal, o: &Options) -> Sheet {
	let t0 = std::time::Instant::now();
	let ff = num(&get(clip, "frameCount"));
	let list: Vec<f64> = match &o.frames {
		Some(f) if !f.is_empty() => f.clone(),
		_ => vec![0.0],
	}
	.iter()
	.map(|f| max_of(&[0.0, min_of(&[ff - 1.0, round(*f)])]))
	.collect();
	let (cw, ch) = (384usize, 320usize);
	let (w, h) = (cw * 2, ch * 2);
	let ncols = o.cols.unwrap_or(list.len().min(4));
	let nrows = list.len().div_ceil(ncols);
	let focus: Vec<JsVal> = o.focus.clone().unwrap_or_default();
	let close = !focus.is_empty() && focus.iter().all(is_focus_obj);
	let points = frame_points(clip, &list, &focus);
	let (vname, vdir, vup) = match &o.view {
		JsVal::Undef => VIEWS[0],
		v => view_of(v).unwrap_or(VIEWS[0]),
	};
	let cam = fit_camera(&points, vdir, vup, cw as f64 / ch as f64, if close { 0.1 } else { 0.3 });
	let (mut xa, mut xb, mut za, mut zb, mut depth) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, 0.0);
	let mut i = 0;
	while i < points.len() {
		let p = [points[i], points.get(i + 1).copied().unwrap_or(f64::NAN), points.get(i + 2).copied().unwrap_or(f64::NAN)];
		xa = min_of(&[xa, p[0]]);
		xb = max_of(&[xb, p[0]]);
		za = min_of(&[za, p[2]]);
		zb = max_of(&[zb, p[2]]);
		depth += cam.d - dot(p, cam.dir);
		i += 3;
	}
	let bounds = [xa.floor() - 2.0, xb.ceil() + 2.0, za.floor() - 2.0, zb.ceil() + 2.0];
	let width = ncols * cw + (ncols - 1) * GAP;
	let height = nrows * ch + (nrows.saturating_sub(1)) * GAP;
	let mut rgba = vec![255u8; width * height * 4];
	let mut cell = Cell::new(w, h, cam);
	for (nn, &f) in list.iter().enumerate() {
		draw_cell(&mut cell, clip, f as usize, bounds, o.outline);
		let (ox, oy) = ((nn % ncols) * (cw + GAP), (nn / ncols) * (ch + GAP));
		for y in 0..ch {
			for x in 0..cw {
				let a = ((y * 2) * w + x * 2) * 3;
				let b = a + w * 3;
				let oo = ((oy + y) * width + ox + x) * 4;
				for k in 0..3 {
					rgba[oo + k] = ((cell.rgb[a + k] as u32 + cell.rgb[a + 3 + k] as u32 + cell.rgb[b + k] as u32 + cell.rgb[b + 3 + k] as u32 + 2) >> 2) as u8;
				}
			}
		}
		let label = format!("{}f{}", o.label.as_ref().filter(|l| !l.is_empty()).map(|l| format!("{l} ")).unwrap_or_default(), ns(f));
		paint_label(&mut rgba, width, height, ox as i64 + 6, oy as i64 + 6, &label);
	}
	let scales: Vec<f64> = items(&get(clip, "characters")).iter().map(|c| num_or(&get(c, "scale"), 1.0)).collect();
	let figure_px = round(1.8 * min_of(&scales) / (2.0 * (depth / (points.len() as f64 / 3.0)) * cam.ty) * ch as f64);
	Sheet { rgba, width, height, frames: list, view: vname.to_string(), figure_px, ms: round(t0.elapsed().as_secs_f64() * 1000.0 * 10.0) / 10.0 }
}
/// stackSheets(sheets): one under the other.
pub fn stack_sheets_r(sheets: &[Sheet]) -> Sheet {
	let width = sheets.iter().map(|s| s.width).max().unwrap_or(0);
	let height = sheets.iter().map(|s| s.height).sum::<usize>() + GAP * sheets.len().saturating_sub(1);
	let mut rgba = vec![255u8; width * height * 4];
	let mut oy = 0;
	for sh in sheets {
		for y in 0..sh.height {
			let from = &sh.rgba[y * sh.width * 4..(y + 1) * sh.width * 4];
			let at = (oy + y) * width * 4;
			rgba[at..at + from.len()].copy_from_slice(from);
		}
		oy += sh.height + GAP;
	}
	Sheet { rgba, width, height, frames: vec![], view: String::new(), figure_px: 0.0, ms: 0.0 }
}

// ---- PNG: stored deflate blocks (no deflate crate is permitted: the pixels are the output, PORT-told.md) ----
fn crc32(data: &[u8], mut c: u32) -> u32 {
	c = !c;
	for &b in data {
		c ^= b as u32;
		for _ in 0..8 {
			c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
		}
	}
	!c
}
fn adler32(data: &[u8]) -> u32 {
	let (mut a, mut b) = (1u32, 0u32);
	for chunk in data.chunks(5552) {
		for &x in chunk {
			a += x as u32;
			b += a;
		}
		a %= 65521;
		b %= 65521;
	}
	(b << 16) | a
}
/// encodePng(rgba, width, height): an RGB PNG (the alpha dropped), its image data in stored deflate blocks.
pub fn encode_png_r(rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
	let mut raw = Vec::with_capacity((width * 3 + 1) * height);
	for y in 0..height {
		raw.push(0);
		for x in 0..width {
			let i = (y * width + x) * 4;
			raw.extend_from_slice(&rgba[i..i + 3]);
		}
	}
	let mut z = vec![0x78, 0x01];
	let blocks: Vec<&[u8]> = if raw.is_empty() { vec![&raw[..]] } else { raw.chunks(65535).collect() };
	for (k, b) in blocks.iter().enumerate() {
		z.push(if k + 1 == blocks.len() { 1 } else { 0 });
		let len = b.len() as u16;
		z.extend_from_slice(&len.to_le_bytes());
		z.extend_from_slice(&(!len).to_le_bytes());
		z.extend_from_slice(b);
	}
	z.extend_from_slice(&adler32(&raw).to_be_bytes());
	let chunk = |kind: &[u8], data: &[u8]| {
		let mut out = (data.len() as u32).to_be_bytes().to_vec();
		out.extend_from_slice(kind);
		out.extend_from_slice(data);
		let mut c = kind.to_vec();
		c.extend_from_slice(data);
		out.extend_from_slice(&crc32(&c, 0).to_be_bytes());
		out
	};
	let mut ihdr = (width as u32).to_be_bytes().to_vec();
	ihdr.extend_from_slice(&(height as u32).to_be_bytes());
	ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
	let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
	png.extend(chunk(b"IHDR", &ihdr));
	png.extend(chunk(b"IDAT", &z));
	png.extend(chunk(b"IEND", &[]));
	png
}
/// SHA-256 of bytes, as hex.
pub fn sha256_hex(data: &[u8]) -> String {
	const K: [u32; 64] = [0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2];
	let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
	let mut msg = data.to_vec();
	let bits = (data.len() as u64).wrapping_mul(8);
	msg.push(0x80);
	while msg.len() % 64 != 56 {
		msg.push(0);
	}
	msg.extend_from_slice(&bits.to_be_bytes());
	for block in msg.chunks(64) {
		let mut w = [0u32; 64];
		for t in 0..16 {
			w[t] = u32::from_be_bytes([block[t * 4], block[t * 4 + 1], block[t * 4 + 2], block[t * 4 + 3]]);
		}
		for t in 16..64 {
			let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
			let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
			w[t] = w[t - 16].wrapping_add(s0).wrapping_add(w[t - 7]).wrapping_add(s1);
		}
		let mut v = h;
		for t in 0..64 {
			let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
			let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
			let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[t]).wrapping_add(w[t]);
			let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
			let mj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
			let t2 = s0.wrapping_add(mj);
			v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
		}
		for k in 0..8 {
			h[k] = h[k].wrapping_add(v[k]);
		}
	}
	h.iter().map(|x| format!("{x:08x}")).collect()
}
/// Base64 of bytes.
pub fn base64(data: &[u8]) -> String {
	const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
	for c in data.chunks(3) {
		let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
		let v = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
		out.push(T[(v >> 18) as usize & 63] as char);
		out.push(T[(v >> 12) as usize & 63] as char);
		out.push(if c.len() > 1 { T[(v >> 6) as usize & 63] as char } else { '=' });
		out.push(if c.len() > 2 { T[v as usize & 63] as char } else { '=' });
	}
	out
}
fn options_of(v: &JsVal) -> Options {
	let frames = get(v, "frames");
	let focus = get(v, "focus");
	let label = get(v, "label");
	Options {
		frames: if frames.is_nullish() { None } else { Some(items(&frames).iter().map(num).collect()) },
		view: get(v, "view"),
		focus: if focus.is_nullish() { None } else { Some(items(&focus)) },
		cols: get(v, "cols").num().map(|x| x as usize),
		label: if truthy(&label) { Some(text(&label)) } else { None },
		outline: same(&get(v, "props"), &s("outline")),
	}
}
fn sheet_js(sh: &Sheet) -> JsVal {
	obj(vec![("rgba", JsVal::Typed("u8".into(), sh.rgba.iter().map(|x| *x as f64).collect())), ("width", n(sh.width as f64)), ("height", n(sh.height as f64)), ("frames", nums(&sh.frames)), ("view", s(sh.view.clone())), ("figurePx", n(sh.figure_px)), ("ms", n(sh.ms))])
}
fn bytes_of(v: &JsVal) -> Vec<u8> {
	items(v).iter().map(|x| u8js(num(x))).collect()
}

/// `encodePng(rgba, width, height)`.
pub fn encode_png(rgba: &JsVal, width: &JsVal, height: &JsVal) -> Res<JsVal> {
	let png = encode_png_r(&bytes_of(rgba), num(width) as usize, num(height) as usize);
	Ok(JsVal::Typed("u8".into(), png.iter().map(|x| *x as f64).collect()))
}

/// `drawSheet(clip, { frames, view = "three", focus, cols, cell = [384, 320], label, props = "solid" } = {})`.
pub fn draw_sheet(clip: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	Ok(sheet_js(&draw_sheet_r(clip, &options_of(arg1))))
}

/// `stackSheets(sheets)`.
pub fn stack_sheets(sheets: &JsVal) -> Res<JsVal> {
	let list: Vec<Sheet> = items(sheets).iter().map(|x| Sheet { rgba: bytes_of(&get(x, "rgba")), width: fnum(x, "width") as usize, height: fnum(x, "height") as usize, frames: vec![], view: String::new(), figure_px: 0.0, ms: 0.0 }).collect();
	let sh = stack_sheets_r(&list);
	Ok(obj(vec![("rgba", JsVal::Typed("u8".into(), sh.rgba.iter().map(|x| *x as f64).collect())), ("width", n(sh.width as f64)), ("height", n(sh.height as f64))]))
}

/// `renderSheet(clip, options)`.
pub fn render_sheet(clip: &JsVal, options: &JsVal) -> Res<JsVal> {
	let t0 = std::time::Instant::now();
	let sh = draw_sheet_r(clip, &options_of(options));
	let png = encode_png_r(&sh.rgba, sh.width, sh.height);
	Ok(obj(vec![("width", n(sh.width as f64)), ("height", n(sh.height as f64)), ("frames", nums(&sh.frames)), ("view", s(sh.view.clone())), ("figurePx", n(sh.figure_px)), ("ms", n(round(t0.elapsed().as_secs_f64() * 1e4) / 10.0)), ("png", JsVal::Typed("u8".into(), png.iter().map(|x| *x as f64).collect()))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("encodePng", |call: &mut Call| {
			let rgba: JsVal = call.arg(0);
			let width: JsVal = call.arg(1);
			let height: JsVal = call.arg(2);
			let result_ = encode_png(&rgba, &width, &height);
			call.done(result_)
		}),
		("drawSheet", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = draw_sheet(&clip, &arg1);
			call.done(result_)
		}),
		("stackSheets", |call: &mut Call| {
			let sheets: JsVal = call.arg(0);
			let result_ = stack_sheets(&sheets);
			call.done(result_)
		}),
		("renderSheet", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let options: JsVal = call.arg(1);
			let result_ = render_sheet(&clip, &options);
			call.done(result_)
		}),
	]
}
