//! The plan's blocked sight lines (src/plan-diagram.js occluder rows): which props hide each subject of the current
//! shot from its camera, as the Studio's page answers it with its own `ports` (App.jsx capturePlanPng passes
//! `{ bounds: studioBounds }`). A port one to one of what that answer runs through:
//! - studio-agent-commands.js `entityWorldBounds` (`geometry`, `boxPoints`, the box rounded to 4 places), over
//!   App.jsx `studioBounds`: an object's box where its route or the bone it rides puts it, a capsule figure's
//!   (character-kind.js `proxyFigureBounds`), a rig character's posed rig (cc-measure page_rig.rs, the port the page
//!   itself answers `measure.bounds` and `measure.attach` with);
//! - studio-geometry-facts.js `occlusionOf`, `occludersOf`, `bodyPoints`; solid-contact.js `contactBody` (with
//!   `drawnOf` over object-travel.js `sceneObjectsAt`); motion3/sightline.js `entry`, `hiddenBy`;
//! - solid-shape.js `solidOf(record).hits`: the sight line against what the viewport draws of a sculpt (its
//!   recipe's parts as cc-shape builds them, the see-through parts left out) or a round primitive (three's
//!   geometries with props.jsx's arguments), each triangle tried as three-mesh-bvh's `raycastFirst` tries it (three's
//!   `Ray.intersectTriangle`, both sides, between 0 and the far distance). The tree is only a speed-up of that test.
//!
//! A loaded model (`MESH_KIND`) has no drawn shape here (the kernel loads no model file), so it hides by its box, as
//! solid-shape.js answers where its file has not loaded. Per-renderer and per-model code of the JS (the primitives'
//! geometries, a capsule figure's box, a rig's bones) is ported as it is (rules 1, 2).
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use cc_doc::json::Value;
use cc_doc::math as m;
use cc_view::camera::framing::is_effectively_hidden;
use cc_view::camera::sightline::{entry, SceneBox};
use cc_view::handles::three::Ray;
use cc_view::scene::three_object::{self as t, M4};

use super::plan_diagram::{field, js_num, or, strict_eq, to_fixed, truthy, State};

/// solid-shape.js SURFACE_M: a point this close behind a surface still shows.
const SURFACE_M: f64 = 0.02;
/// motion3/sightline.js HIDDEN_SHARE.
const HIDDEN_SHARE: f64 = 0.5;
/// studio-geometry-facts.js BODY_GAP and GRID.
const BODY_GAP: f64 = 1.0 / 20.0;
const GRID: [f64; 3] = [1.0 / 6.0, 1.0 / 2.0, 5.0 / 6.0];
/// object-colors.js GREY_BOX.
const GREY_BOX: &str = "#c2c6c8";
/// character-kind.js CORE_STEP_M.
const CORE_STEP_M: f64 = 0.1;
const DEG: f64 = m::PI / 180.0;
/// solid-shape.js SCULPT_CACHE (per drawing thread here).
const SCULPT_CACHE: usize = 32;

/// What the page's `ports` read here: the scene's stage (its cast, as the viewport session holds it), the timeline's
/// frame count (a route's timing) and the look the page cuts its rigs from (`FIGURE ?? "block"`).
pub struct Ports<'a> {
	/// the scene (its stage and its objects): a rig character grouped under a scene object rides that object's
	/// ObjectCarrier, as the page's mounted rig does
	pub scene: &'a Value,
	pub stage: &'a Value,
	pub frame_count: f64,
	pub look: String,
}

/// `entityWorldBounds`: the box (rounded to 4 places) and the posed points its bounds carry.
#[derive(Clone, Debug)]
pub struct Bounds {
	pub min: [f64; 3],
	pub max: [f64; 3],
	pub points: Option<Vec<[f64; 3]>>,
}

/// One blocked sight line: the subject and the object that hides it (`occludersOf`).
#[derive(Clone, Debug)]
pub struct Hit {
	pub subject_id: Value,
	pub by_object_id: Value,
}

fn xyz_of(v: Option<&Value>) -> Option<[f64; 3]> {
	let v = v?;
	Some([js_num(v.get("x")), js_num(v.get("y")), js_num(v.get("z"))])
}

fn str_of(v: Option<&Value>) -> Option<&str> {
	v.and_then(Value::as_str)
}

/// `new THREE.Box3(min, max).applyMatrix4(m)`: the eight corners moved (an empty box stays as it is).
fn box_moved(min: [f64; 3], max: [f64; 3], e: &M4) -> ([f64; 3], [f64; 3]) {
	if max[0] < min[0] || max[1] < min[1] || max[2] < min[2] {
		return (min, max);
	}
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for c in 0..8 {
		let p = [if c & 4 == 0 { min[0] } else { max[0] }, if c & 2 == 0 { min[1] } else { max[1] }, if c & 1 == 0 { min[2] } else { max[2] }];
		let q = t::apply_m4(p, e);
		for a in 0..3 {
			// Box3.expandByPoint: Math.min / Math.max
			lo[a] = js_min2(lo[a], q[a]);
			hi[a] = js_max2(hi[a], q[a]);
		}
	}
	(lo, hi)
}

fn js_min2(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else {
		a.min(b)
	}
}
fn js_max2(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else {
		a.max(b)
	}
}

/// `new THREE.Matrix4().compose(position (x, y ?? 0, z), Euler XYZ of rotX, rot, rotZ (?? 0, degrees), scale)` of
/// a record (studioBounds).
fn record_matrix(o: &Value) -> M4 {
	let q = t::q_from_euler([or(o.get("rotX"), 0.0) * m::PI / 180.0, or(o.get("rot"), 0.0) * m::PI / 180.0, or(o.get("rotZ"), 0.0) * m::PI / 180.0], t::Order::Xyz);
	t::compose([field(o, "x"), or(o.get("y"), 0.0), field(o, "z")], q, [field(o, "scaleX"), field(o, "scaleY"), field(o, "scaleZ")])
}

/// The record's own box (footprint x height, base on y = 0): None where it has no footprint (the JS throws).
fn record_box(o: &Value) -> Option<([f64; 3], [f64; 3])> {
	let fp = o.get("footprint").filter(|f| matches!(f, Value::Obj(_)))?;
	let (w, d) = (js_num(fp.get("width")), js_num(fp.get("depth")));
	Some(([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, js_num(o.get("height")), d / 2.0]))
}

/// character-kind.js `proxyFigureBounds(character, placement)`: the box and its core points.
fn proxy_figure_bounds(character: &Value, frame: f64) -> (([f64; 3], [f64; 3]), Vec<[f64; 3]>) {
	let placement = cc_view::scene::root_path::placement_at(character, frame);
	let named = match &placement.posture {
		Value::Null => character.get("posture").cloned().unwrap_or(Value::Null),
		p => p.clone(),
	};
	let posture = match named.as_str() {
		Some("sit") => "sit",
		Some("lie") => "lie",
		_ => "stand",
	};
	// the placement is the record with its place: its scale is the record's
	let scale = character.get("scale").and_then(Value::as_f64).filter(|s| s.is_finite()).unwrap_or(1.0);
	let stature = scale;
	let x = if placement.x.is_finite() { placement.x } else { or(character.get("x"), 0.0) };
	let y = match placement.y {
		Some(y) if y.is_finite() => y,
		_ => or(character.get("y"), 0.0),
	};
	let z = if placement.z.is_finite() { placement.z } else { or(character.get("z"), 0.0) };
	let rot = if placement.rot.is_finite() { placement.rot } else { or(character.get("rot"), 0.0) };
	let yaw = rot * m::PI / 180.0;
	let (bmin, bmax) = cc_gpu::characters::box_person_box(posture);
	let world = |l: [f64; 3]| {
		let (sx, sy, sz) = (l[0] * stature, l[1] * stature, l[2] * stature);
		[x + sx * m::cos(yaw) + sz * m::sin(yaw), y + sy, z - sx * m::sin(yaw) + sz * m::cos(yaw)]
	};
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for lx in [bmin[0], bmax[0]] {
		for ly in [bmin[1], bmax[1]] {
			for lz in [bmin[2], bmax[2]] {
				let w = world([lx, ly, lz]);
				for a in 0..3 {
					min[a] = js_min2(min[a], w[a]);
					max[a] = js_max2(max[a], w[a]);
				}
			}
		}
	}
	// proxyFigureCore: lines along the box's longest side, as many across as its thinnest side fits
	let size = [bmax[0] - bmin[0], bmax[1] - bmin[1], bmax[2] - bmin[2]];
	let mid = [(bmax[0] + bmin[0]) / 2.0, (bmax[1] + bmin[1]) / 2.0, (bmax[2] + bmin[2]) / 2.0];
	let mut order = [0usize, 1, 2];
	// Array.prototype.sort is stable: equal sizes keep their order
	order.sort_by(|a, b| size[*b].partial_cmp(&size[*a]).unwrap_or(std::cmp::Ordering::Equal));
	let [long, across, thin] = order;
	let r = size[thin] / 2.0;
	let count = (m::ceil((size[across] - 2.0 * r) / (2.0 * r)) + 1.0).max(1.0) as usize;
	let mut points = Vec::new();
	for j in 0..count {
		let (mut a, mut b) = (mid, mid);
		let off = if count == 1 { 0.0 } else { -size[across] / 2.0 + r + (j as f64 * (size[across] - 2.0 * r)) / (count - 1) as f64 };
		a[long] = bmin[long] + r;
		b[long] = bmax[long] - r;
		a[across] += off;
		b[across] += off;
		let steps = m::ceil(m::hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]) / CORE_STEP_M).max(1.0) as usize;
		for i in 0..=steps {
			let k = i as f64 / steps as f64;
			points.push(world([a[0] + k * (b[0] - a[0]), a[1] + k * (b[1] - a[1]), a[2] + k * (b[2] - a[2])]));
		}
	}
	((min, max), points)
}

impl Ports<'_> {
	/// App.jsx `studioBounds({ entity, frame, state })`: (min, max) and the posed points; None where the page throws
	/// (no rig to measure, no attachment frame, a record with no footprint).
	fn studio_bounds(&self, entity: &Value, state: &State) -> Option<(([f64; 3], [f64; 3]), Option<Vec<[f64; 3]>>)> {
		let frame = state.frame;
		if truthy(entity.get("renderer")) {
			let (lo, hi) = record_box(entity)?;
			if let Some(attach) = entity.get("attach").filter(|a| truthy(Some(a))) {
				// the frame the bone it rides gives it (measure.attach); the page's fallback for a figure with no rig
				// (sceneObjectWorldMatrix) has no reader here
				let character = str_of(attach.get("characterId")).unwrap_or("");
				let rig = cc_measure::page_rig::attach_frame_in(self.scene, frame as u32, character, str_of(attach.get("bone")))?;
				return Some((box_moved(lo, hi, &t::mul(&rig, &record_matrix(entity))), None));
			}
			// objectTransformAt over `{ ...entity, ...at }` (a route that does not face its travel leaves rot null: 0)
			let object = match cc_view::scene::object_path::object_transform_at(entity, frame, self.frame_count) {
				Some(at) => {
					let mut o = entity.clone();
					o.set("x", Value::Num(at.x));
					o.set("y", Value::Num(at.y));
					o.set("z", Value::Num(at.z));
					o.set("rot", at.rot.map_or(Value::Null, Value::Num));
					o
				}
				None => entity.clone(),
			};
			let (lo, hi) = record_box(&object)?;
			return Some((box_moved(lo, hi, &record_matrix(&object)), None));
		}
		let cast = cc_view::scene::figure::opened_cast(self.stage);
		let original = cast.iter().find(|c| strict_eq(c.get("id"), entity.get("id"))).or_else(|| cast.iter().find(|c| strict_eq(c.get("model"), entity.get("model"))))?;
		if str_of(original.get("model")) == Some("proxy-figure") {
			let (b, points) = proxy_figure_bounds(original, frame);
			return Some((b, Some(points)));
		}
		let measured = cc_measure::page_rig::rig_bounds(self.scene, frame as u32, entity, frame, &self.look)?;
		let points = measured.get("points").and_then(Value::as_arr).map(|l| l.iter().filter_map(|p| xyz_of(Some(p))).collect());
		Some(((xyz_of(measured.get("min"))?, xyz_of(measured.get("max"))?), points))
	}

	/// `entityWorldBounds(entity, state, ports)`: None where the JS answers null (it caught a throw).
	pub fn entity_world_bounds(&self, entity: &Value, state: &State) -> Option<Bounds> {
		let (corners, body): (Vec<[f64; 3]>, Option<Vec<[f64; 3]>>) = if !truthy(entity.get("renderer")) || truthy(entity.get("attach")) || truthy(entity.get("path")) {
			// boxPoints: refused unless every bound is a number and min <= max
			let ((lo, hi), points) = self.studio_bounds(entity, state)?;
			if (0..3).any(|a| !lo[a].is_finite() || !hi[a].is_finite() || lo[a] > hi[a]) {
				return None;
			}
			let mut c = Vec::new();
			for x in [lo[0], hi[0]] {
				for y in [lo[1], hi[1]] {
					for z in [lo[2], hi[2]] {
						c.push([x, y, z]);
					}
				}
			}
			(c, points)
		} else {
			let fp = entity.get("footprint").filter(|f| matches!(f, Value::Obj(_)))?;
			let q = t::q_from_euler([field(entity, "rotX") * DEG, field(entity, "rot") * DEG, field(entity, "rotZ") * DEG], t::Order::Xyz);
			let w = js_num(fp.get("width")) * field(entity, "scaleX") / 2.0;
			let d = js_num(fp.get("depth")) * field(entity, "scaleZ") / 2.0;
			let pos = [field(entity, "x"), or(entity.get("y"), 0.0), field(entity, "z")];
			let mut c = Vec::new();
			for x in [-w, w] {
				for y in [0.0, field(entity, "height") * field(entity, "scaleY")] {
					for z in [-d, d] {
						let v = t::apply_quat([x, y, z], q);
						c.push([v[0] + pos[0], v[1] + pos[1], v[2] + pos[2]]);
					}
				}
			}
			(c, None)
		};
		// aabb, then Number(v.toFixed(4))
		let round4 = |v: f64| to_fixed(v, 4).parse::<f64>().unwrap_or(f64::NAN);
		let (mut min, mut max) = ([0.0; 3], [0.0; 3]);
		for a in 0..3 {
			let vals: Vec<f64> = corners.iter().map(|p| p[a]).collect();
			min[a] = round4(vals.iter().fold(f64::INFINITY, |x, &y| js_min2(x, y)));
			max[a] = round4(vals.iter().fold(f64::NEG_INFINITY, |x, &y| js_max2(x, y)));
		}
		Some(Bounds { min, max, points: body })
	}

	/// `bodyPoints(subject, state, ports, bounds)`.
	fn body_points(&self, subject: &Value, state: &State, bounds: &Bounds) -> Vec<[f64; 3]> {
		let mut posed = bounds.points.clone();
		if posed.is_none() && !truthy(subject.get("renderer")) {
			posed = self.studio_bounds(subject, state).and_then(|(_, p)| p);
		}
		let gap = (bounds.max[1] - bounds.min[1]) * BODY_GAP;
		let mut kept: Vec<[f64; 3]> = Vec::new();
		for p in posed.unwrap_or_default() {
			if kept.iter().all(|q| m::hypot3(p[0] - q[0], p[1] - q[1], p[2] - q[2]) >= gap) {
				kept.push(p);
			}
		}
		if !kept.is_empty() {
			return kept;
		}
		let at = |a: usize, k: f64| bounds.min[a] + (bounds.max[a] - bounds.min[a]) * k;
		let mut out = Vec::new();
		for i in GRID {
			for j in GRID {
				for k in GRID {
					out.push([at(0, i), at(1, j), at(2, k)]);
				}
			}
		}
		out
	}

	/// solid-contact.js `contactBody(o, worldBox, state)`: the motion box and the drawn solid; None where it has none.
	fn contact_body(&self, o: &Value, state: &State, drawn: &Option<Vec<Value>>) -> Option<(SceneBox, Option<Solid>)> {
		// drawnOf: the record where the route draws it on the frame, its route left off
		let moved;
		let o = match drawn {
			Some(list) if !truthy(o.get("attach")) => match list.iter().find(|r| strict_eq(r.get("id"), o.get("id"))) {
				Some(at) if at != o => {
					let mut c = at.clone();
					c.set("path", Value::Null);
					moved = c;
					&moved
				}
				_ => o,
			},
			_ => o,
		};
		let id = js_key(o.get("id"));
		if truthy(o.get("attach")) || truthy(o.get("path")) {
			let b = self.entity_world_bounds(o, state)?;
			let half = [(b.max[0] - b.min[0]) / 2.0, (b.max[1] - b.min[1]) / 2.0, (b.max[2] - b.min[2]) / 2.0];
			let pos = [(b.min[0] + b.max[0]) / 2.0, b.min[1], (b.min[2] + b.max[2]) / 2.0];
			return Some((SceneBox { id, pos, r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], half, skipped: false }, None));
		}
		// objectSize: footprint and height (?? 1) times the scale (?? 1)
		let fp = o.get("footprint");
		let size = [or(fp.and_then(|f| f.get("width")), 1.0) * or(o.get("scaleX"), 1.0), or(o.get("height"), 1.0) * or(o.get("scaleY"), 1.0), or(fp.and_then(|f| f.get("depth")), 1.0) * or(o.get("scaleZ"), 1.0)];
		if !(size[0] > 0.0 && size[1] > 0.0 && size[2] > 0.0) {
			return None;
		}
		let r = mul3(&rx(or(o.get("rotX"), 0.0)), &mul3(&ry(or(o.get("rot"), 0.0)), &rz(or(o.get("rotZ"), 0.0))));
		let b = SceneBox { id, pos: [or(o.get("x"), 0.0), or(o.get("y"), 0.0), or(o.get("z"), 0.0)], r, half: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0], skipped: false };
		Some((b, solid_of(o)))
	}

	/// `occludersOf(subject, cameraPosition, state, ports, subjectBounds)` over `occlusionOf`.
	pub fn occluders(&self, subject: &Value, eye: [f64; 3], state: &State, bounds: &Bounds) -> Vec<Hit> {
		let travels = state.objects.iter().any(|o| truthy(o.get("path")) || truthy(o.get("showOnlyInTake")));
		let drawn = travels.then(|| cc_view::furniture::plan_board::objects_at(state.objects, state.frame, self.frame_count, &cc_view::scene::object_travel::Tracks(&[])));
		// the boxes by id in the order a JS object keeps its keys, the solids, the boxes the camera stands in
		let mut boxes: Vec<(String, SceneBox, Option<Solid>, bool)> = Vec::new();
		for o in state.objects {
			if strict_eq(o.get("id"), subject.get("id")) || o.get("attach").and_then(|a| a.get("characterId")).is_some_and(|c| strict_eq(Some(c), subject.get("id"))) || is_effectively_hidden(o, state.objects, state.characters) {
				continue;
			}
			let Some((b, solid)) = self.contact_body(o, state, &drawn) else { continue };
			let skip = solid.is_none() && entry(eye, eye, &b).is_some();
			let key = b.id.clone();
			match boxes.iter_mut().find(|e| e.0 == key) {
				Some(e) => {
					// a later record of the same id: its box and solid replace the first's, the skip adds up
					e.1 = b;
					if solid.is_some() {
						e.2 = solid;
					}
					e.3 |= skip;
				}
				None => boxes.push((key, b, solid, skip)),
			}
		}
		order_keys(&mut boxes);
		let points = self.body_points(subject, state, bounds);
		let mut count: HashMap<String, usize> = HashMap::new();
		let mut hidden_points = 0usize;
		for p in &points {
			let hiders: Vec<&(String, SceneBox, Option<Solid>, bool)> = boxes.iter().filter(|(_, b, solid, skip)| !skip && entry(eye, *p, b).is_some() && solid.as_ref().is_none_or(|s| s.hits(b, eye, *p))).collect();
			if hiders.is_empty() {
				continue;
			}
			hidden_points += 1;
			// the hider nearest the camera on this sight line (the first of equals)
			let mut near = hiders[0];
			for h in &hiders[1..] {
				if entry(eye, *p, &h.1).unwrap_or(f64::NAN) < entry(eye, *p, &near.1).unwrap_or(f64::NAN) {
					near = h;
				}
			}
			*count.entry(near.0.clone()).or_default() += 1;
		}
		if !(hidden_points as f64 >= HIDDEN_SHARE * points.len() as f64) {
			return Vec::new();
		}
		state.objects.iter().filter(|o| count.get(&js_key(o.get("id"))).is_some_and(|n| *n > 0)).map(|o| Hit { subject_id: subject.get("id").cloned().unwrap_or(Value::Null), by_object_id: o.get("id").cloned().unwrap_or(Value::Null) }).collect()
	}
}

/// A record id as a JS object key (`String(id)`).
fn js_key(v: Option<&Value>) -> String {
	match v {
		None => "undefined".into(),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Num(n)) => cc_doc::json::fmt_number(*n),
		Some(Value::Null) => "null".into(),
		Some(Value::Bool(b)) => b.to_string(),
		Some(other) => other.to_json(),
	}
}

/// `Object.entries` order: the keys that are array indices first, ascending, then the rest as inserted.
fn order_keys<T>(entries: &mut Vec<(String, T, Option<Solid>, bool)>) {
	let index = |k: &str| -> Option<u32> {
		if k == "0" {
			return Some(0);
		}
		if k.is_empty() || k.starts_with('0') || !k.bytes().all(|b| b.is_ascii_digit()) {
			return None;
		}
		k.parse::<u32>().ok().filter(|n| *n < u32::MAX)
	};
	let mut indexed: Vec<(u32, usize)> = entries.iter().enumerate().filter_map(|(i, e)| index(&e.0).map(|n| (n, i))).collect();
	if indexed.is_empty() {
		return;
	}
	indexed.sort();
	let taken: Vec<usize> = indexed.iter().map(|(_, i)| *i).collect();
	let mut all: Vec<Option<(String, T, Option<Solid>, bool)>> = entries.drain(..).map(Some).collect();
	let mut out = Vec::with_capacity(all.len());
	for i in &taken {
		out.push(all[*i].take().expect("an entry once"));
	}
	out.extend(all.into_iter().flatten());
	*entries = out;
}

/// motion3/compiler/math.js `rx`, `ry`, `rz` (degrees) and `mul`.
fn rx(d: f64) -> [[f64; 3]; 3] {
	let tt = d * m::PI / 180.0;
	let (c, s) = (m::cos(tt), m::sin(tt));
	[[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
fn ry(d: f64) -> [[f64; 3]; 3] {
	let tt = d * m::PI / 180.0;
	let (c, s) = (m::cos(tt), m::sin(tt));
	[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
fn rz(d: f64) -> [[f64; 3]; 3] {
	let tt = d * m::PI / 180.0;
	let (c, s) = (m::cos(tt), m::sin(tt));
	[[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}
fn mul3(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
	let mut c = [[0.0; 3]; 3];
	for i in 0..3 {
		for j in 0..3 {
			c[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
		}
	}
	c
}

// ---- solid-shape.js: the drawn shape a sight line meets ----

/// Triangles in the shape's own frame, as the tree's float32 positions hold them.
type Tris = Vec<[[f64; 3]; 3]>;

/// solid-shape.js `shapes()`, built only where something is drawn (`full` not null): the triangles a sight line is
/// stopped by (`opaque`; none when every drawn part is see-through). A sculpt or a primitive is never drawn in clay, so
/// `full` itself is not read.
struct Shape {
	opaque: Option<Rc<Tris>>,
}

#[derive(Clone)]
enum Source {
	Sculpt { recipe: Value, color: Option<String> },
	Primitive(String),
}

/// `solidOf(record)` as the sight line reads it (`hits`).
#[derive(Clone)]
pub struct Solid {
	size: [f64; 3],
	clear_look: bool,
	source: Option<Source>,
	built: RefCell<Option<Option<Rc<Shape>>>>,
}

thread_local! {
	static SCULPTS: RefCell<Vec<(String, Option<Rc<Shape>>)>> = const { RefCell::new(Vec::new()) };
	static PRIMITIVES: RefCell<HashMap<String, Rc<Shape>>> = RefCell::new(HashMap::new());
}

/// solid-shape.js `seeThroughLook({ material, finish, color }, over)`.
fn see_through_look(look: &Value, over: Option<&str>) -> bool {
	let material = str_of(look.get("material")).unwrap_or("");
	let Some(preset) = cc_gpu::material_look::preset(material) else { return false };
	let transmission = preset.physical.as_ref().and_then(|p| p.transmission).unwrap_or(0.0);
	if !(transmission > 0.0) {
		return false;
	}
	let tint_style = cc_gpu::material_look::look_tint_opt(str_of(look.get("color")), Some(material));
	let mut tint = t::color_style(&tint_style).unwrap_or([1.0; 3]);
	if let Some(over) = over.filter(|o| *o != GREY_BOX) {
		if let Some(c) = t::color_style(over) {
			tint = [tint[0] * c[0], tint[1] * c[1], tint[2] * c[2]];
		}
	}
	let roughness = str_of(look.get("finish")).and_then(cc_gpu::material_look::finish_roughness).unwrap_or(preset.roughness);
	let s = tint.map(t::linear_to_srgb);
	let lightness = 0.2126 * s[0] + 0.7152 * s[1] + 0.0722 * s[2];
	transmission * lightness >= 0.5 && roughness < 0.5
}

/// `solidOf(record)`: None where its box is its shape.
fn solid_of(record: &Value) -> Option<Solid> {
	let fp = record.get("footprint");
	let size = [js_num(fp.and_then(|f| f.get("width"))), js_num(record.get("height")), js_num(fp.and_then(|f| f.get("depth")))];
	if !size.iter().all(|v| *v > 0.0) {
		return None;
	}
	let renderer = str_of(record.get("renderer")).unwrap_or("");
	let clear_look = cc_gpu::material_look::LOOK_RENDERERS.contains(&renderer) && see_through_look(record, None);
	let source = if renderer == "sculpt" && truthy(record.get("recipe").and_then(|r| r.get("parts"))) {
		Some(Source::Sculpt { recipe: record.get("recipe").cloned().unwrap_or(Value::Null), color: str_of(record.get("color")).map(str::to_lowercase) })
	} else if matches!(renderer, "sphere" | "capsule" | "cylinder" | "cone") {
		Some(Source::Primitive(renderer.to_string()))
	} else {
		None
	};
	if source.is_none() && !clear_look {
		return None;
	}
	Some(Solid { size, clear_look, source, built: RefCell::new(None) })
}

/// The triangles of an indexed or plain list of float32 positions moved by `e` (`bvhOf`: `applyMatrix4`, then
/// stored as float32).
fn push_tris(out: &mut Vec<[f64; 3]>, pos: &[[f64; 3]], index: Option<&[u32]>, e: &M4) {
	let n = index.map_or(pos.len(), <[u32]>::len);
	for i in 0..n {
		let k = index.map_or(i, |ix| ix[i] as usize);
		let Some(v) = pos.get(k) else { continue };
		let w = t::apply_m4(*v, e);
		out.push([w[0] as f32 as f64, w[1] as f32 as f64, w[2] as f32 as f64]);
	}
}

fn tris_of(points: Vec<[f64; 3]>) -> Option<Rc<Tris>> {
	if points.is_empty() {
		return None;
	}
	Some(Rc::new(points.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect()))
}

/// `sculptBvh(recipe, color)`: buildSculptGroup with the see-through parts in the clear material; None where it throws
/// or draws nothing.
fn sculpt_shape(recipe: &Value, color: Option<&str>) -> Option<Rc<Shape>> {
	let over = color.filter(|c| *c != GREY_BOX);
	let key = format!("{}|{}", over.unwrap_or(""), recipe.to_json());
	if let Some(hit) = SCULPTS.with(|c| c.borrow().iter().find(|(k, _)| *k == key).map(|(_, s)| s.clone())) {
		return hit;
	}
	let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Rc<Shape>> {
		let expanded = cc_shape::recipe::expand_sculpt_parts(recipe);
		let mut parts: Vec<(String, &Value)> = Vec::new();
		for p in &expanded {
			if truthy(p.get("op")) {
				continue;
			}
			let id = js_key(p.get("id"));
			if !parts.iter().any(|(k, _)| *k == id) {
				parts.push((id, p));
			}
		}
		let steps = cc_shape::group::GroupSteps::crate_steps(&|_| 0.0);
		let meshes = cc_shape::group::try_build_sculpt_group_flat_with(&expanded, &steps, &mut Vec::new()).ok()?;
		let mut full = Vec::new();
		let mut opaque = Vec::new();
		let mut clear_mesh = false;
		for mesh in &meshes {
			// materialFor(part): a part the map does not hold throws (its look is read from undefined)
			let part = parts.iter().find(|(k, _)| *k == mesh.name).map(|(_, p)| *p)?;
			let clear = see_through_look(part, color);
			clear_mesh |= clear;
			let Some(attr) = mesh.geometry.attribute("position") else { continue };
			let pos: Vec<[f64; 3]> = attr.array.chunks_exact(attr.size).map(|c| [c[0] as f64, c[1] as f64, c[2] as f64]).collect();
			let index = mesh.geometry.index.as_deref();
			let world = cc_shape::three_quaternion::compose(mesh.position, mesh.quaternion, mesh.scale);
			let copies: Vec<M4> = match &mesh.instances {
				Some(inst) => (0..inst.count).map(|k| {
					let mut e = [0.0; 16];
					for (j, v) in e.iter_mut().enumerate() {
						*v = inst.matrix.get(16 * k + j).copied().unwrap_or(0.0) as f64;
					}
					t::mul(&world, &e)
				}).collect(),
				None => vec![world],
			};
			for e in &copies {
				push_tris(&mut full, &pos, index, e);
				if !clear {
					push_tris(&mut opaque, &pos, index, e);
				}
			}
		}
		let full = tris_of(full)?;
		let opaque = if clear_mesh { tris_of(opaque) } else { Some(full) };
		Some(Rc::new(Shape { opaque }))
	}))
	.ok()
	.flatten();
	SCULPTS.with(|c| {
		let mut c = c.borrow_mut();
		c.push((key, built.clone()));
		if c.len() > SCULPT_CACHE {
			c.remove(0);
		}
	});
	built
}

/// The round primitives' geometries with props.jsx's arguments, stood on y = 0.
fn primitive_shape(kind: &str) -> Option<Rc<Shape>> {
	if let Some(s) = PRIMITIVES.with(|c| c.borrow().get(kind).cloned()) {
		return Some(s);
	}
	use cc_view::scene::three_geometry as g;
	let geometry = match kind {
		"sphere" => g::sphere_geometry(0.5, 28, 18).translate(0.0, 0.5, 0.0),
		"capsule" => g::capsule_geometry(0.35, 0.7, 6, 18).translate(0.0, 0.7, 0.0),
		"cylinder" => g::cylinder_geometry(0.5, 0.5, 1.0, 26, "CylinderGeometry").translate(0.0, 0.5, 0.0),
		"cone" => g::cone_geometry(0.5, 1.0, 26).translate(0.0, 0.5, 0.0),
		_ => return None,
	};
	let pos: Vec<[f64; 3]> = geometry.position.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
	let mut out = Vec::new();
	push_tris(&mut out, &pos, geometry.index.as_deref(), &t::IDENTITY);
	let full = tris_of(out)?;
	let shape = Rc::new(Shape { opaque: Some(full) });
	PRIMITIVES.with(|c| c.borrow_mut().insert(kind.to_string(), shape.clone()));
	Some(shape)
}

impl Solid {
	fn shape(&self) -> Option<Rc<Shape>> {
		if let Some(s) = self.built.borrow().as_ref() {
			return s.clone();
		}
		let s = match &self.source {
			Some(Source::Sculpt { recipe, color }) => sculpt_shape(recipe, color.as_deref()),
			Some(Source::Primitive(kind)) => primitive_shape(kind),
			None => None,
		};
		*self.built.borrow_mut() = Some(s.clone());
		s
	}

	/// `hits(box, eye, p)`: the segment eye -> p crosses the drawn surface (short of the last SURFACE_M).
	pub fn hits(&self, b: &SceneBox, eye: [f64; 3], p: [f64; 3]) -> bool {
		if self.clear_look {
			return false;
		}
		let Some(shape) = self.shape() else { return true };
		let scale = [2.0 * b.half[0] / self.size[0], 2.0 * b.half[1] / self.size[1], 2.0 * b.half[2] / self.size[2]];
		let local = |q: [f64; 3]| -> [f64; 3] {
			let mut out = [0.0; 3];
			for (i, o) in out.iter_mut().enumerate() {
				*o = (b.r[0][i] * (q[0] - b.pos[0]) + b.r[1][i] * (q[1] - b.pos[1]) + b.r[2][i] * (q[2] - b.pos[2])) / scale[i];
			}
			out
		};
		let (a, z) = (local(eye), local(p));
		let along = [z[0] - a[0], z[1] - a[1], z[2] - a[2]];
		let length = m::sqrt(along[0] * along[0] + along[1] * along[1] + along[2] * along[2]);
		let span = m::hypot3(p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]);
		let Some(tris) = shape.opaque.as_ref() else { return false };
		if !(length > 0.0) || span <= SURFACE_M {
			return false;
		}
		// Vector3.divideScalar: times 1 / length
		let inv = 1.0 / length;
		let ray = Ray { origin: a, direction: [along[0] * inv, along[1] * inv, along[2] * inv] };
		let far = length * (1.0 - SURFACE_M / span);
		tris.iter().any(|tri| {
			ray.intersect_triangle(tri[0], tri[1], tri[2], false).is_some_and(|q| {
				let d = [q[0] - a[0], q[1] - a[1], q[2] - a[2]];
				let distance = m::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
				(0.0..=far).contains(&distance)
			})
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_sphere_hides_a_point_behind_it_and_not_one_beside_it() {
		let record = cc_doc::json::parse(r#"{"id":"ball","renderer":"sphere","x":0,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"footprint":{"width":1,"depth":1},"height":1}"#).unwrap();
		let solid = solid_of(&record).expect("a sphere has a drawn shape");
		let b = SceneBox { id: "ball".into(), pos: [0.0; 3], r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], half: [0.5; 3], skipped: false };
		assert!(solid.hits(&b, [0.0, 0.5, -5.0], [0.0, 0.5, 5.0]));
		// through the box's corner, outside the ball
		assert!(!solid.hits(&b, [0.48, 0.02, -5.0], [0.48, 0.02, 5.0]));
	}

	#[test]
	fn object_keys_that_are_indices_come_first() {
		let mut v: Vec<(String, (), Option<Solid>, bool)> = ["b", "2", "a", "1"].iter().map(|k| (k.to_string(), (), None, false)).collect();
		order_keys(&mut v);
		assert_eq!(v.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(), ["1", "2", "b", "a"]);
	}
}
