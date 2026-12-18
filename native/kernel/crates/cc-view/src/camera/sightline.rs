//! Port of `src/motion3/sightline.js` (54 lines), lane page-camera: what stands between a camera and the subjects'
//! joints at a frame, as camera-travel.js reads it. Pure over a compile's posed joints and the boxes its scene gives
//! at that frame (`Subjects`). The JS is the specification; what looks wrong is ported as it is.
//!
//! A body's own solid (`solids[id].hits`, src/solid-shape.js: a sculpt's, a round primitive's or a loaded model's
//! drawn shape) stays the page's: `Solids` names the records that have one and carries the answers the page gave; a
//! sight line that crosses such a box and has no answer yet is listed in `needs` (and counts as hidden meanwhile), the
//! caller answers them and calls again. A record without a solid hides by its box, as in the JS.

use super::three_math::{js_max, js_min};
use cc_doc::json::{fmt_number, Value};
use cc_doc::math;
use std::cell::RefCell;
use std::collections::HashMap;

const EPS: f64 = 1e-6;
/// Share of the joints a box must hide to count (a hand on a table is not the table hiding the character).
const MIN_HIDDEN: f64 = 0.05;
/// Share of the body hidden at which the character counts as hidden from a camera.
pub const HIDDEN_SHARE: f64 = 0.5;

/// A scene box `{ pos (base centre), R, half }` and whether the sight line passes it (`ignore`, `carried`).
#[derive(Debug, Clone, PartialEq)]
pub struct SceneBox {
	pub id: String,
	pub pos: [f64; 3],
	pub r: [[f64; 3]; 3],
	pub half: [f64; 3],
	/// `!box?.half || box.ignore || box.carried`: passed by every sight line.
	pub skipped: bool,
}

/// A compile's out as the sight line and camera-travel.js read it: the posed joints per frame (`out.frames[k].s.P`,
/// from `f0`) and the boxes `out.ctx.objectsAt(frame)` gives (`boxes[k]` for frame `f0 + k`; a frame past the end
/// reads the last, as frame_shot's combined compile clamps it).
#[derive(Debug, Clone, Default)]
pub struct Subjects {
	pub f0: f64,
	pub frames: Vec<Vec<[f64; 3]>>,
	pub boxes: Vec<Vec<SceneBox>>,
}

fn num(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn vec3(v: Option<&Value>) -> [f64; 3] {
	let a = v.and_then(Value::as_arr).unwrap_or(&[]);
	[num(a.first()), num(a.get(1)), num(a.get(2))]
}

/// One `objectsAt(frame)` answer (`{ id: box }`, in its key order) as boxes.
pub fn boxes_of(value: &Value) -> Vec<SceneBox> {
	let truthy = |v: Option<&Value>| super::camera_performance::truthy(v);
	value
		.as_obj()
		.unwrap_or(&[])
		.iter()
		.map(|(id, b)| {
			let rows = b.get("R").and_then(Value::as_arr).unwrap_or(&[]);
			SceneBox {
				id: id.clone(),
				pos: vec3(b.get("pos")),
				r: [vec3(rows.first()), vec3(rows.get(1)), vec3(rows.get(2))],
				half: vec3(b.get("half")),
				skipped: !truthy(b.get("half")) || truthy(b.get("ignore")) || truthy(b.get("carried")),
			}
		})
		.collect()
}

impl Subjects {
	/// `{ f0, frames: [[[x, y, z], ...], ...], boxes: [{ id: box }, ...] }`: what the page sends for a compile.
	pub fn from_value(v: &Value) -> Subjects {
		let f0 = v.get("f0").and_then(Value::as_f64).unwrap_or(0.0);
		let frames = v.get("frames").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|f| f.as_arr().unwrap_or(&[]).iter().map(|p| vec3(Some(p))).collect()).collect();
		let boxes = v.get("boxes").and_then(Value::as_arr).unwrap_or(&[]).iter().map(boxes_of).collect();
		Subjects { f0, frames, boxes }
	}

	/// JS `jointsAt(out, f)`: `out.frames?.[f - (out.f0 ?? 0)]?.s.P ?? []`.
	pub fn joints_at(&self, f: f64) -> &[[f64; 3]] {
		let k = f - self.f0;
		if k < 0.0 || k.fract() != 0.0 || k as usize >= self.frames.len() {
			return &[];
		}
		&self.frames[k as usize]
	}

	/// `out.ctx.objectsAt(f)`.
	pub fn boxes_at(&self, f: f64) -> &[SceneBox] {
		if self.boxes.is_empty() {
			return &[];
		}
		let k = (f - self.f0).max(0.0).min((self.boxes.len() - 1) as f64);
		let k = if k.is_nan() { 0 } else { k as usize };
		&self.boxes[k]
	}
}

/// The records with a solid of their own and what the page answered for their sight lines (`solids` of the JS as
/// `{ ids: [id...], hits: [[id, frame, eye, p, hit]...] }`); the sight lines it has not answered yet (`needs`).
#[derive(Debug, Default)]
pub struct Solids {
	pub ids: Vec<String>,
	pub hits: HashMap<String, bool>,
	pub needs: RefCell<Vec<(String, f64, [f64; 3], [f64; 3])>>,
	asked: RefCell<std::collections::HashSet<String>>,
}

fn key(id: &str, f: f64, eye: [f64; 3], p: [f64; 3]) -> String {
	let n = |v: f64| if v.is_finite() { fmt_number(v) } else { super::cuts::js_number_text(v) };
	format!("{id}|{}|{},{},{}|{},{},{}", n(f), n(eye[0]), n(eye[1]), n(eye[2]), n(p[0]), n(p[1]), n(p[2]))
}

impl Solids {
	/// `{ ids, hits }` (absent: no record has a solid).
	pub fn from_value(v: Option<&Value>) -> Solids {
		let Some(v) = v else { return Solids::default() };
		let ids = v.get("ids").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_str).map(str::to_string).collect();
		let point = |x: Option<&Value>| vec3(x);
		let hits = v
			.get("hits")
			.and_then(Value::as_arr)
			.unwrap_or(&[])
			.iter()
			.filter_map(|h| {
				let h = h.as_arr()?;
				let id = h.first()?.as_str()?;
				Some((key(id, num(h.get(1)), point(h.get(2)), point(h.get(3))), super::camera_performance::truthy(h.get(4))))
			})
			.collect();
		Solids { ids, hits, needs: RefCell::new(Vec::new()), asked: RefCell::new(Default::default()) }
	}

	/// `!solids[id] || solids[id].hits(box, eye, p)` for a sight line that enters the box at frame `f`.
	fn hits(&self, id: &str, f: f64, eye: [f64; 3], p: [f64; 3]) -> bool {
		if !self.ids.iter().any(|i| i == id) {
			return true;
		}
		let k = key(id, f, eye, p);
		if let Some(hit) = self.hits.get(&k) {
			return *hit;
		}
		if self.asked.borrow_mut().insert(k) {
			self.needs.borrow_mut().push((id.to_string(), f, eye, p));
		}
		true
	}

	/// The sight lines still to answer, as `[[id, frame, eye, p]...]`; None when there are none.
	pub fn needs_value(&self) -> Option<Value> {
		let needs = self.needs.borrow();
		if needs.is_empty() {
			return None;
		}
		let arr = |v: [f64; 3]| Value::Arr(v.iter().map(|x| Value::Num(*x)).collect());
		Some(Value::Arr(needs.iter().map(|(id, f, e, p)| Value::Arr(vec![Value::str(id.clone()), Value::Num(*f), arr(*e), arr(*p)])).collect()))
	}
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// JS `entry(eye, p, box)`: where the segment from eye to p enters the box, as 0..1 of its length; None on a miss.
pub fn entry(eye: [f64; 3], p: [f64; 3], b: &SceneBox) -> Option<f64> {
	let axis = |i: usize| [b.r[0][i], b.r[1][i], b.r[2][i]];
	let c = [b.pos[0] + b.r[0][1] * b.half[1], b.pos[1] + b.r[1][1] * b.half[1], b.pos[2] + b.r[2][1] * b.half[1]];
	let d = sub(p, eye);
	let o = sub(eye, c);
	let (mut lo, mut hi) = (0.0, 1.0);
	for i in 0..3 {
		let a = axis(i);
		let start = dot(o, a);
		let step = dot(d, a);
		let h = b.half[i];
		if step.abs() < EPS {
			if start.abs() > h {
				return None;
			}
			continue;
		}
		let t0 = (-h - start) / step;
		let t1 = (h - start) / step;
		lo = js_max(lo, js_min(t0, t1));
		hi = js_min(hi, js_max(t0, t1));
		if lo > hi {
			return None;
		}
	}
	Some(lo)
}

/// JS `hiddenBy(boxes, eye, points, skip, solids)` (no skip) at frame `f`: `(id, count of points)` in the boxes' order.
pub fn hidden_by(boxes: &[SceneBox], eye: [f64; 3], points: &[[f64; 3]], f: f64, solids: &Solids) -> Vec<(String, usize)> {
	let mut by: Vec<(String, usize)> = Vec::new();
	for b in boxes {
		if b.skipped {
			continue;
		}
		for p in points {
			if entry(eye, *p, b).is_some() && solids.hits(&b.id, f, eye, *p) {
				match by.iter_mut().find(|(id, _)| *id == b.id) {
					Some(e) => e.1 += 1,
					None => by.push((b.id.clone(), 1)),
				}
			}
		}
	}
	by
}

/// JS `blockersAt(out, eye, f, [], solids)`: `(share of the joints behind any box, the ids that hide at least
/// MIN_HIDDEN of them, sorted)`.
pub fn blockers_at(out: &Subjects, eye: [f64; 3], f: f64, solids: &Solids) -> (f64, Vec<String>) {
	let joints = out.joints_at(f);
	let boxes = out.boxes_at(f);
	if joints.is_empty() {
		return (0.0, Vec::new());
	}
	let n = joints.len() as f64;
	let mut ids: Vec<String> = hidden_by(boxes, eye, joints, f, solids).into_iter().filter(|(_, c)| *c as f64 / n >= MIN_HIDDEN).map(|(id, _)| id).collect();
	ids.sort();
	ids.dedup();
	let hidden = joints.iter().filter(|p| !hidden_by(boxes, eye, &[**p], f, solids).is_empty()).count() as f64;
	(math::round((hidden / n) * 100.0) / 100.0, ids)
}
