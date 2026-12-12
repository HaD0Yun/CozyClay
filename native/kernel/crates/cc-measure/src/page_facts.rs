//! The model-facing facts the Studio page made with its own vector arithmetic, ported one function per JS function
//! (lane facts): the sight line (src/sightline.js), the drawn body of a record and how deep two bodies stand in each
//! other (src/solid-contact.js), the shot geometry (src/studio-geometry-facts.js), the relation rows
//! (src/studio-relations.js), the parent frame of a grouped object (src/studio-local-frame.js), the subject projection
//! and box corners of the placement commands (src/studio-agent-commands.js `projectSubject`, `geometry`), the export
//! framing's outline and landing (src/studio-export-framing.js), the pixel box and readability floors of the lighting
//! check (src/studio-lighting-check.js `pixelBox`, `underFloor`) and the height of a new box person pin
//! (src/box-person-path.js `pinRest`).
//!
//! Every method is session-free: arguments in, the answer in the shape the JS function returned. The page's glue
//! gathers what the other modules give (a record as drawn on the frame, its world box, the posed points the bounds port
//! answers, a character's display name) and hands it over as plain data. The vector, turn and camera arithmetic is
//! three.js r187's in its own order (crate cc-view `scene::three_object` and `camera::three_math`), so a number may
//! differ from the JS only in the last digits of a double.

use cc_doc::json::Value;
use cc_doc::math;
use cc_view::camera::three_math::perspective_projection;
use cc_view::handles::object_patch::{to_fixed, to_fixed_text};
use cc_view::scene::three_object::{self as t, Order, M4, Q, V3};

use crate::page_solid::{Placed, Solid};

/// The methods this module answers (crate cc-viewport routes them here).
pub const METHODS: [&str; 22] = [
	"measure.segmentAabb",
	"measure.sideOfAxis",
	"measure.axisOrder",
	"measure.bodyPoints",
	"measure.occlusion",
	"measure.outlinePoints",
	"measure.subjectView",
	"measure.shotCamera",
	"measure.shotGeometry",
	"measure.contactBox",
	"measure.interpenetration",
	"measure.topIn",
	"measure.projectSubject",
	"measure.boxCorners",
	"measure.relations",
	"measure.inView",
	"measure.localToWorld",
	"measure.worldToLocal",
	"measure.localReadback",
	"measure.exportOutline",
	"measure.exportLanding",
	"measure.lightingBoxes",
];

/// The methods beside `METHODS` (the readability floor and a new pin's height), kept apart so the list above reads as
/// the geometry it is.
pub const MORE_METHODS: [&str; 4] = ["measure.underFloor", "measure.pinRest", "measure.sessionCamera", "measure.basisAxis"];

const DEG: f64 = math::PI / 180.0;

// ------------------------------------------------------------------------------------------------ plain data

fn num(v: Option<&Value>) -> f64 {
	match v {
		Some(Value::Num(n)) => *n,
		Some(Value::Bool(b)) => {
			if *b {
				1.0
			} else {
				0.0
			}
		}
		Some(Value::Null) => 0.0,
		Some(Value::Str(s)) => {
			let s = s.trim();
			if s.is_empty() {
				0.0
			} else {
				s.parse().unwrap_or(f64::NAN)
			}
		}
		_ => f64::NAN,
	}
}
/// `value ?? or` of a number field.
fn num_or(v: Option<&Value>, or: f64) -> f64 {
	match v {
		None | Some(Value::Null) => or,
		other => num(other),
	}
}
/// JS truthiness of a field.
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}
/// A point given as `{ x, y, z }` or `[x, y, z]` (`p[0] ?? p.x`); a missing y reads `y ?? 0` where `y0` says so.
fn xyz(v: Option<&Value>) -> V3 {
	match v {
		Some(Value::Arr(a)) => [num(a.first()), num(a.get(1)), num(a.get(2))],
		Some(o @ Value::Obj(_)) => [num(o.get("x")), num(o.get("y")), num(o.get("z"))],
		_ => [f64::NAN; 3],
	}
}
fn xyz_y0(v: Option<&Value>) -> V3 {
	match v {
		Some(o @ Value::Obj(_)) => [num(o.get("x")), num_or(o.get("y"), 0.0), num(o.get("z"))],
		other => xyz(other),
	}
}
fn points(v: Option<&Value>) -> Vec<V3> {
	v.and_then(Value::as_arr).unwrap_or(&[]).iter().map(|p| xyz(Some(p))).collect()
}
fn n(x: f64) -> Value {
	Value::Num(x)
}
fn obj_xyz(p: V3) -> Value {
	Value::obj(vec![("x", n(p[0])), ("y", n(p[1])), ("z", n(p[2]))])
}
fn arr3(p: V3) -> Value {
	Value::Arr(vec![n(p[0]), n(p[1]), n(p[2])])
}
fn text(v: Option<&Value>) -> Option<&str> {
	v.and_then(Value::as_str)
}
/// A world box `{ min: { x, y, z }, max }`.
#[derive(Clone, Copy, Debug)]
pub struct Aabb {
	pub min: V3,
	pub max: V3,
}
fn aabb_of(v: Option<&Value>) -> Option<Aabb> {
	let v = v.filter(|v| matches!(v, Value::Obj(_)))?;
	Some(Aabb { min: xyz(v.get("min")), max: xyz(v.get("max")) })
}
fn aabb_value(b: &Aabb) -> Value {
	Value::obj(vec![("min", obj_xyz(b.min)), ("max", obj_xyz(b.max))])
}
/// `Math.round(v * 1000) / 1000 + 0`.
fn round3(v: f64) -> f64 {
	math::round(v * 1000.0) / 1000.0 + 0.0
}
/// `Math.round(v * 100) / 100 + 0`.
fn r2(v: f64) -> f64 {
	math::round(v * 100.0) / 100.0 + 0.0
}
/// JS `Math.min(...xs)` (Infinity for none, NaN wins).
fn js_min(xs: impl IntoIterator<Item = f64>) -> f64 {
	let mut m = f64::INFINITY;
	for x in xs {
		if x.is_nan() {
			return f64::NAN;
		}
		if x < m {
			m = x;
		}
	}
	m
}
fn js_max(xs: impl IntoIterator<Item = f64>) -> f64 {
	let mut m = f64::NEG_INFINITY;
	for x in xs {
		if x.is_nan() {
			return f64::NAN;
		}
		if x > m {
			m = x;
		}
	}
	m
}
/// JS `Math.max(a, b)` / `Math.min(a, b)` (NaN wins).
fn max2(a: f64, b: f64) -> f64 {
	js_max([a, b])
}
fn min2(a: f64, b: f64) -> f64 {
	js_min([a, b])
}

// ------------------------------------------------------------------------------------------------ the camera

/// A three.js PerspectiveCamera with no parent, after updateMatrixWorld: its place, view matrix and projection.
#[derive(Clone, Debug)]
pub struct Lens {
	pub position: V3,
	pub world: M4,
	pub inverse: M4,
	pub projection: M4,
	pub fov: f64,
	pub near: f64,
}

impl Lens {
	/// `new PerspectiveCamera(fov, aspect, near, far)`, its place and quaternion set, `updateMatrixWorld()`.
	pub fn new(fov_deg: f64, aspect: f64, near: f64, far: f64, position: V3, q: Q) -> Lens {
		let world = t::compose(position, q, [1.0, 1.0, 1.0]);
		let (p, dq, s) = t::decompose(&world);
		let inverse = if s == [1.0, 1.0, 1.0] { t::invert(&world) } else { t::invert(&t::compose(p, dq, [1.0, 1.0, 1.0])) };
		Lens { position, world, inverse, projection: perspective_projection(fov_deg, aspect, near, far, 1.0, None).e, fov: fov_deg, near }
	}
	/// The same camera after `lookAt(target)` (up +Y).
	pub fn looking(fov_deg: f64, aspect: f64, near: f64, far: f64, position: V3, target: V3) -> Lens {
		Lens::new(fov_deg, aspect, near, far, position, look_quaternion(position, target))
	}
	/// `Vector3.project(camera)`.
	pub fn project(&self, p: V3) -> V3 {
		t::apply_m4(t::apply_m4(p, &self.inverse), &self.projection)
	}
	/// `camera.getWorldDirection()`.
	pub fn direction(&self) -> V3 {
		let e = &self.world;
		t::scale(t::normalize([e[8], e[9], e[10]]), -1.0)
	}
}

/// `Object3D.lookAt` of a camera at `eye`: Matrix4.lookAt(eye, target, up +Y) turned to a quaternion.
pub fn look_quaternion(eye: V3, target: V3) -> Q {
	let mut z = t::sub(eye, target);
	if t::length_sq(z) == 0.0 {
		z[2] = 1.0;
	}
	z = t::normalize(z);
	let up = [0.0, 1.0, 0.0];
	let mut x = t::cross(up, z);
	if t::length_sq(x) == 0.0 {
		if (up[2] as f64).abs() == 1.0 {
			z[0] += 0.0001;
		} else {
			z[2] += 0.0001;
		}
		z = t::normalize(z);
		x = t::cross(up, z);
	}
	x = t::normalize(x);
	let y = t::cross(z, x);
	let mut m = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
	m[0] = x[0];
	m[4] = y[0];
	m[8] = z[0];
	m[1] = x[1];
	m[5] = y[1];
	m[9] = z[1];
	m[2] = x[2];
	m[6] = y[2];
	m[10] = z[2];
	t::q_from_rotation(&m)
}

/// A studio camera `{ position, lookAt, yaw? }`.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
	pub position: V3,
	pub look_at: V3,
	pub yaw: Option<f64>,
}
fn aim_of(v: Option<&Value>) -> Option<Aim> {
	let v = v.filter(|v| matches!(v, Value::Obj(_)))?;
	Some(Aim { position: xyz(v.get("position")), look_at: xyz(v.get("lookAt")), yaw: v.get("yaw").filter(|y| !y.is_null()).map(|y| num(Some(y))) })
}

// ------------------------------------------------------------------------------------------------ sightline.js

/// A motion box: base centre, rows of the turn, half sizes (motion3/scene.js).
#[derive(Clone, Copy, Debug)]
pub struct MBox {
	pub pos: V3,
	pub r: [V3; 3],
	pub half: V3,
}
const IDENTITY: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

impl MBox {
	fn placed(&self) -> Placed {
		Placed::new(self.pos, self.r, self.half)
	}
	fn value(&self) -> Value {
		Value::obj(vec![("pos", arr3(self.pos)), ("R", Value::Arr(self.r.iter().map(|row| arr3(*row)).collect())), ("half", arr3(self.half))])
	}
	fn of(v: Option<&Value>) -> Option<MBox> {
		let v = v.filter(|v| matches!(v, Value::Obj(_)))?;
		let rr = v.get("R").and_then(Value::as_arr).unwrap_or(&[]);
		Some(MBox { pos: xyz(v.get("pos")), r: [xyz(rr.first()), xyz(rr.get(1)), xyz(rr.get(2))], half: xyz(v.get("half")) })
	}
}

/// sightline.js `entry`: where the segment eye -> p enters the box, as 0..1 of its length; None when it misses.
pub fn entry(eye: V3, p: V3, b: &MBox) -> Option<f64> {
	const EPS: f64 = 1e-6;
	let c: V3 = std::array::from_fn(|i| b.pos[i] + b.r[i][1] * b.half[1]);
	let d = t::sub(p, eye);
	let o = t::sub(eye, c);
	let (mut lo, mut hi) = (0.0f64, 1.0f64);
	for i in 0..3 {
		let a = [b.r[0][i], b.r[1][i], b.r[2][i]];
		let start = t::dot(o, a);
		let step = t::dot(d, a);
		let h = b.half[i];
		if step.abs() < EPS {
			if start.abs() > h {
				return None;
			}
			continue;
		}
		let t0 = (-h - start) / step;
		let t1 = (h - start) / step;
		lo = max2(lo, min2(t0, t1));
		hi = min2(hi, max2(t0, t1));
		if lo > hi {
			return None;
		}
	}
	Some(lo)
}

/// sightline.js `HIDDEN_SHARE`.
pub const HIDDEN_SHARE: f64 = 0.5;

// ------------------------------------------------------------------------------------------------ solid-contact.js

/// A body as solid-contact.js reads it: its motion box and its drawn solid (None: the box is the shape).
pub struct Body {
	pub b: MBox,
	pub solid: Option<Solid>,
}

fn rot3(axis: usize, d: f64) -> [V3; 3] {
	let th = d * math::PI / 180.0;
	let (c, s) = (math::cos(th), math::sin(th));
	match axis {
		0 => [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
		1 => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
		_ => [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
	}
}
fn mul3(a: &[V3; 3], b: &[V3; 3]) -> [V3; 3] {
	let mut c = [[0.0; 3]; 3];
	for i in 0..3 {
		for j in 0..3 {
			c[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
		}
	}
	c
}

/// object-size.js `objectSize`: width, height, depth.
fn object_size(o: &Value) -> V3 {
	[num_or(o.path(&["footprint", "width"]), 1.0) * num_or(o.get("scaleX"), 1.0), num_or(o.get("height"), 1.0) * num_or(o.get("scaleY"), 1.0), num_or(o.path(&["footprint", "depth"]), 1.0) * num_or(o.get("scaleZ"), 1.0)]
}

/// solid-contact.js `contactBody` of a record as drawn (the glue hands the record drawnOf answers): its motion box and
/// solid; for an attached or routed record the world box `world` stands in (None without it). Err where the JS throws.
pub fn contact_body(record: &Value, world: Option<Aabb>) -> Result<Option<Body>, String> {
	if truthy(record.get("attach")) || truthy(record.get("path")) {
		let Some(w) = world else { return Ok(None) };
		let half: V3 = std::array::from_fn(|i| (w.max[i] - w.min[i]) / 2.0);
		return Ok(Some(Body { b: MBox { pos: [(w.min[0] + w.max[0]) / 2.0, w.min[1], (w.min[2] + w.max[2]) / 2.0], r: IDENTITY, half }, solid: None }));
	}
	let size = object_size(record);
	if !(size[0] > 0.0 && size[1] > 0.0 && size[2] > 0.0) {
		return Ok(None);
	}
	let r = mul3(&rot3(0, num_or(record.get("rotX"), 0.0)), &mul3(&rot3(1, num_or(record.get("rot"), 0.0)), &rot3(2, num_or(record.get("rotZ"), 0.0))));
	let pos = [num_or(record.get("x"), 0.0), num_or(record.get("y"), 0.0), num_or(record.get("z"), 0.0)];
	Ok(Some(Body { b: MBox { pos, r, half: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0] }, solid: Solid::of(record)? }))
}

fn in_box(b: &MBox, p: V3) -> V3 {
	let d: V3 = std::array::from_fn(|i| p[i] - b.pos[i] - b.r[i][1] * b.half[1]);
	std::array::from_fn(|i| b.r[0][i] * d[0] + b.r[1][i] * d[1] + b.r[2][i] * d[2])
}
fn box_depth(b: &MBox, p: V3) -> f64 {
	let q = in_box(b, p);
	max2(0.0, js_min((0..3).map(|i| b.half[i] - q[i].abs())))
}
/// How far the world point lies inside the body (0 outside): its solid's answer, else its box's.
fn depth_in(body: &Body, p: V3) -> f64 {
	match &body.solid {
		Some(s) => match s.depth(&body.b.placed(), p) {
			Some(d) if !d.is_nan() => d,
			_ => box_depth(&body.b, p),
		},
		None => box_depth(&body.b, p),
	}
}

/// solid-contact.js `topIn`: the highest world height at which the body reaches into the region, or None.
pub fn top_in(body: &Body, min: V3, max: V3) -> Option<f64> {
	if let Some(s) = &body.solid {
		match s.top(&body.b.placed(), min, max) {
			Some(v) if v.is_finite() => return Some(v),
			_ => {
				if s.depth(&body.b.placed(), min).is_some_and(f64::is_finite) {
					return None;
				}
			}
		}
	}
	let MBox { pos, r, half } = body.b;
	let mut corners = Vec::new();
	for x in [-1.0, 1.0] {
		for y in [0.0, 2.0] {
			for z in [-1.0, 1.0] {
				let c: V3 = std::array::from_fn(|i| pos[i] + r[i][0] * x * half[0] + r[i][1] * y * half[1] + r[i][2] * z * half[2]);
				corners.push(c);
			}
		}
	}
	let lo = |i: usize| js_min(corners.iter().map(|c| c[i]));
	let hi = |i: usize| js_max(corners.iter().map(|c| c[i]));
	if ![0, 2].iter().all(|&i| lo(i) < max[i] && hi(i) > min[i]) || lo(1) > max[1] || hi(1) < min[1] {
		return None;
	}
	Some(min2(hi(1), max[1]))
}

const TOUCH_M: f64 = 0.03;
const BONE_M: f64 = 0.015;
const LIMB_STEP_M: f64 = 0.01;
const BODY_SHARE: f64 = 0.25;
const BODY_GAP_M: f64 = 0.1;
const CONTACT_GRID: usize = 8;

fn gap4(p: &[f64; 4], q: &[f64; 4]) -> f64 {
	math::hypot3(p[0] - q[0], p[1] - q[1], p[2] - q[2])
}
/// A body's bone points as [x, y, z, r], and points every LIMB_STEP_M along each of its bones.
fn limbs(pts: &[V3], bones: &[(usize, usize)], radii: Option<&[f64]>) -> Vec<[f64; 4]> {
	let p: Vec<[f64; 4]> = pts.iter().enumerate().map(|(i, q)| [q[0], q[1], q[2], radii.and_then(|r| r.get(i)).copied().unwrap_or(0.0)]).collect();
	let mut out = p.clone();
	for &(i, j) in bones {
		let (Some(a), Some(b)) = (p.get(i), p.get(j)) else { continue };
		let count = math::ceil(gap4(a, b) / LIMB_STEP_M);
		let steps = max2(0.0, count - 1.0) as usize;
		for s in 0..steps {
			let f = (s as f64 + 1.0) / count;
			out.push(std::array::from_fn(|k| a[k] + f * (b[k] - a[k])));
		}
	}
	out
}
fn thin(points: &[[f64; 4]]) -> Vec<[f64; 4]> {
	let mut kept: Vec<[f64; 4]> = Vec::new();
	for p in points {
		if !kept.iter().any(|q| gap4(p, q) < BODY_GAP_M) {
			kept.push(*p);
		}
	}
	kept
}
fn reach(p: &[f64; 4]) -> f64 {
	if p[3] != 0.0 && !p[3].is_nan() {
		p[3]
	} else {
		BODY_GAP_M / 2.0
	}
}
fn shares(a: &[[f64; 4]], b: &[[f64; 4]]) -> bool {
	let own = thin(a);
	own.iter().filter(|p| b.iter().any(|q| gap4(p, q) < reach(p) + reach(q))).count() as f64 >= BODY_SHARE * own.len() as f64
}
const AXES6: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
fn ball_depth(body: &Body, p: &[f64; 4]) -> f64 {
	let at = depth_in(body, [p[0], p[1], p[2]]);
	if at > 0.0 || p[3] == 0.0 || p[3].is_nan() {
		at + if at > 0.0 { p[3] } else { 0.0 }
	} else {
		js_max(AXES6.iter().map(|e| depth_in(body, std::array::from_fn(|k| p[k] + e[k] * p[3]))))
	}
}

/// One side of `interpenetration`: an object's body, or a character's posed points.
pub enum Piece {
	Body(Body),
	Points { points: Vec<V3>, bones: Vec<(usize, usize)>, radii: Option<Vec<f64>> },
}

/// A world box as `{ x: { min, max }, y, z }`.
type Spans = [(f64, f64); 3];
fn spans_of(v: Option<&Value>) -> Spans {
	let axis = |k: &str| {
		let a = v.and_then(|v| v.get(k));
		(num(a.and_then(|a| a.get("min"))), num(a.and_then(|a| a.get("max"))))
	};
	[axis("x"), axis("y"), axis("z")]
}

/// solid-contact.js `interpenetration`: how deep two posed things stand inside each other (m), 0 when they only
/// touch; None where the caller's box overlap stands.
pub fn interpenetration(a: Option<&Piece>, b: Option<&Piece>, box_a: &Spans, box_b: &Spans) -> Option<f64> {
	let (a, b) = (a?, b?);
	let empty = |p: &Piece| matches!(p, Piece::Points { points, .. } if points.is_empty());
	if empty(a) || empty(b) {
		return None;
	}
	let within: Spans = std::array::from_fn(|k| (max2(box_a[k].0, box_b[k].0), min2(box_a[k].1, box_b[k].1)));
	if let (Piece::Points { points: pa, bones: ba, radii: Some(ra) }, Piece::Points { points: pb, bones: bb, radii: Some(rb) }) = (a, b) {
		let (la, lb) = (limbs(pa, ba, Some(ra)), limbs(pb, bb, Some(rb)));
		let mut deepest = 0.0f64;
		for p in &la {
			for q in &lb {
				deepest = max2(deepest, p[3] + q[3] - gap4(p, q));
			}
		}
		return Some(if deepest > TOUCH_M { deepest } else { 0.0 });
	}
	// pts(x): limbs of its points and radii, its bones left out (as the JS's own `pts`)
	let pts = |p: &Piece| match p {
		Piece::Points { points, radii, .. } => limbs(points, &[], radii.as_deref()),
		Piece::Body(_) => Vec::new(),
	};
	match (a, b) {
		(Piece::Points { .. }, Piece::Points { .. }) => Some(if shares(&pts(a), &pts(b)) || shares(&pts(b), &pts(a)) { 1.0 } else { 0.0 }),
		(Piece::Points { points, bones, radii }, Piece::Body(body)) | (Piece::Body(body), Piece::Points { points, bones, radii }) => {
			let own = limbs(points, bones, radii.as_deref());
			let floor = if radii.is_some() { TOUCH_M } else { BONE_M };
			let near = |p: &[f64; 4]| {
				let pad = TOUCH_M + p[3];
				(0..3).all(|i| p[i] >= within[i].0 - pad && p[i] <= within[i].1 + pad)
			};
			let deepest = js_max(std::iter::once(0.0).chain(own.iter().filter(|p| near(p)).map(|p| ball_depth(body, p))));
			Some(if deepest > floor { deepest } else { 0.0 })
		}
		(Piece::Body(ba), Piece::Body(bb)) => {
			let mut deepest = 0.0f64;
			let at = |k: usize, i: usize| within[k].0 + ((i as f64 + 0.5) / CONTACT_GRID as f64) * (within[k].1 - within[k].0);
			for i in 0..CONTACT_GRID {
				for j in 0..CONTACT_GRID {
					for k in 0..CONTACT_GRID {
						let p = [at(0, i), at(1, j), at(2, k)];
						let in_a = depth_in(ba, p);
						if in_a > 0.0 {
							let in_b = depth_in(bb, p);
							if in_b > 0.0 {
								deepest = js_max([deepest, in_a, in_b]);
							}
						}
					}
				}
			}
			Some(if deepest > TOUCH_M { deepest } else { 0.0 })
		}
	}
}

// ------------------------------------------------------------------------------------------------ studio-geometry-facts.js

const ON_AXIS_M: f64 = 0.05;
const GEO_EPS: f64 = 1e-9;
const BODY_GAP: f64 = 1.0 / 20.0;
const GRID: [f64; 3] = [1.0 / 6.0, 1.0 / 2.0, 5.0 / 6.0];
const LIMIT_SHOTS: usize = 8;
const LIMIT_SUBJECTS: usize = 24;
const LIMIT_PAIRS: usize = 24;
const LIMIT_OCCLUDERS: usize = 8;

/// `segmentIntersectsAabb`: does the segment p0 -> p1 pass through the box? Slab test over t in [0, 1].
pub fn segment_intersects_aabb(p0: V3, p1: V3, b: &Aabb) -> bool {
	let (mut t0, mut t1) = (0.0f64, 1.0f64);
	for a in 0..3 {
		let d = p1[a] - p0[a];
		if d.abs() < GEO_EPS {
			if p0[a] < b.min[a] || p0[a] > b.max[a] {
				return false;
			}
			continue;
		}
		let (mut near, mut far) = ((b.min[a] - p0[a]) / d, (b.max[a] - p0[a]) / d);
		if near > far {
			std::mem::swap(&mut near, &mut far);
		}
		t0 = max2(t0, near);
		t1 = min2(t1, far);
		if t0 > t1 {
			return false;
		}
	}
	true
}

/// `sideOfAxis`: "left", "right" or "on-axis" of the line a -> b seen from above; None when a and b share a spot.
pub fn side_of_axis(a: V3, b: V3, p: V3) -> Option<&'static str> {
	let (ax, az) = (b[0] - a[0], b[2] - a[2]);
	let length = math::hypot(ax, az);
	if length < GEO_EPS {
		return None;
	}
	let offset = (az * (p[0] - a[0]) - ax * (p[2] - a[2])) / length;
	Some(if offset.abs() < ON_AXIS_M {
		"on-axis"
	} else if offset > 0.0 {
		"left"
	} else {
		"right"
	})
}

/// A subject of the cast: its id and where it stands.
#[derive(Clone, Debug)]
pub struct Spot {
	pub id: String,
	pub x: f64,
	pub z: f64,
}
fn spots(v: Option<&Value>) -> Vec<Spot> {
	v.and_then(Value::as_arr).unwrap_or(&[]).iter().map(|e| Spot { id: text(e.get("id")).unwrap_or("").to_string(), x: num(e.get("x")), z: num(e.get("z")) }).collect()
}
fn by_id(p: &Spot, q: &Spot) -> std::cmp::Ordering {
	utf16_cmp(&p.id, &q.id)
}
/// JS string comparison (`<`): by UTF-16 code units.
fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
	a.encode_utf16().cmp(b.encode_utf16())
}
/// A stable sort by a JS comparator answering a number (NaN and 0 keep the order).
fn sort_by_num<T>(v: &mut [T], f: impl Fn(&T, &T) -> f64) {
	v.sort_by(|a, b| {
		let d = f(a, b);
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
}

/// `axisSubjects` after `primarySubjects`: `subjects` the primary subjects (sorted by id), `rest` the other visible cast
/// in cast order; the leading pair, sorted by id. `named`: the shot names its subjects.
pub fn axis_order(mut subjects: Vec<Spot>, mut rest: Vec<Spot>, named: bool, camera: V3) -> Vec<Spot> {
	let near = |e: &Spot| math::hypot(e.x - camera[0], e.z - camera[2]);
	if !named {
		sort_by_num(&mut subjects, |p, q| near(p) - near(q));
	}
	sort_by_num(&mut rest, |p, q| near(p) - near(q));
	let mut out: Vec<Spot> = subjects.into_iter().chain(rest).take(2).collect();
	out.sort_by(by_id);
	out
}

/// `bodyPoints`: the posed points thinned to one per BODY_GAP of the body's height, else a 3 x 3 x 3 grid inside its box.
pub fn body_points(posed: &[V3], b: &Aabb) -> Vec<V3> {
	let gap = (b.max[1] - b.min[1]) * BODY_GAP;
	let mut kept: Vec<V3> = Vec::new();
	for p in posed {
		if kept.iter().all(|q| math::hypot3(p[0] - q[0], p[1] - q[1], p[2] - q[2]) >= gap) {
			kept.push(*p);
		}
	}
	if !kept.is_empty() {
		return kept;
	}
	let at = |a: usize, k: f64| b.min[a] + (b.max[a] - b.min[a]) * k;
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

/// A record of the stage for the sight line, as the glue hands it: its id, whom it rides, whether it is hidden, the
/// record as drawn on the frame and, for an attached or routed one, its world box.
pub struct Prop {
	pub id: String,
	pub attach_to: Option<String>,
	pub hidden: bool,
	pub record: Value,
	pub world: Option<Aabb>,
}
fn props_of(v: Option<&Value>) -> Vec<Prop> {
	v.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|o| Prop {
			id: text(o.get("id")).unwrap_or("").to_string(),
			attach_to: text(o.get("attachTo")).map(str::to_string),
			hidden: o.get("hidden").and_then(Value::as_bool) == Some(true),
			record: o.get("record").cloned().unwrap_or(Value::Null),
			world: aabb_of(o.get("world")),
		})
		.collect()
}

/// The answer of `occlusionOf`.
#[derive(Clone, Debug, Default)]
pub struct Occlusion {
	pub share: f64,
	pub hidden: bool,
	pub by: Vec<(String, f64)>,
}
impl Occlusion {
	fn value(&self) -> Value {
		Value::obj(vec![("share", n(self.share)), ("hidden", Value::Bool(self.hidden)), ("by", Value::Arr(self.by.iter().map(|(id, s)| Value::obj(vec![("id", Value::str(id.clone())), ("share", n(*s))])).collect()))])
	}
}

/// `occlusionOf`: how much the props hide the subject (its body points `pts`) from the eye.
pub fn occlusion(subject_id: &str, eye: V3, pts: &[V3], props: &[Prop]) -> Result<Occlusion, String> {
	let mut bodies: Vec<(&str, Body)> = Vec::new();
	let mut skip: Vec<&str> = Vec::new();
	for o in props {
		if o.id == subject_id || o.attach_to.as_deref() == Some(subject_id) || o.hidden {
			continue;
		}
		let Some(body) = contact_body(&o.record, o.world)? else { continue };
		if body.solid.is_none() && entry(eye, eye, &body.b).is_some() {
			skip.push(&o.id);
		}
		// a later record of the same id stands in for an earlier one (the JS keys its boxes by id)
		bodies.retain(|(id, _)| *id != o.id);
		bodies.push((&o.id, body));
	}
	let hiders = |p: V3| -> Vec<usize> {
		bodies
			.iter()
			.enumerate()
			.filter(|(_, (id, body))| !skip.contains(id) && entry(eye, p, &body.b).is_some() && body.solid.as_ref().is_none_or(|s| s.hits(&body.b.placed(), eye, p)))
			.map(|(k, _)| k)
			.collect()
	};
	let mut count: Vec<usize> = vec![0; bodies.len()];
	let mut hidden_points = 0usize;
	for p in pts {
		let ids = hiders(*p);
		if ids.is_empty() {
			continue;
		}
		hidden_points += 1;
		let enter = |k: usize| entry(eye, *p, &bodies[k].1.b).unwrap_or(f64::NAN);
		let mut best = ids[0];
		for &k in &ids[1..] {
			if enter(k) < enter(best) {
				best = k;
			}
		}
		count[best] += 1;
	}
	let total = pts.len() as f64;
	let mut by = Vec::new();
	for o in props {
		if let Some(k) = bodies.iter().position(|(id, _)| *id == o.id) {
			if count[k] > 0 && !by.iter().any(|(id, _): &(String, f64)| *id == o.id) {
				by.push((o.id.clone(), count[k] as f64 / total));
			}
		}
	}
	Ok(Occlusion { share: hidden_points as f64 / total, hidden: hidden_points as f64 >= HIDDEN_SHARE * total, by })
}

/// A subject as the glue hands it: its id, its world box (None: not measured) and the posed points its bounds carry.
pub struct Subject {
	pub id: String,
	pub bounds: Option<Aabb>,
	pub posed: Vec<V3>,
	pub radii: Option<Vec<f64>>,
	pub raw: Vec<V3>,
}
fn subject_of(v: &Value) -> Subject {
	let radii: Option<Vec<f64>> = v.get("radii").and_then(Value::as_arr).filter(|r| !r.is_empty()).map(|r| r.iter().map(|x| num(Some(x))).collect());
	Subject { id: text(v.get("id")).unwrap_or("").to_string(), bounds: aabb_of(v.get("bounds")), posed: points(v.get("posed")), radii, raw: points(v.get("points")) }
}
/// The occlusion of one subject (none without its bounds).
fn occlusion_of(s: &Subject, eye: V3, props: &[Prop]) -> Result<Occlusion, String> {
	match &s.bounds {
		None => Ok(Occlusion::default()),
		Some(b) => occlusion(&s.id, eye, &body_points(&s.posed, b), props),
	}
}

/// `outlinePoints`: each point with a drawn radius replaced by the four points of its outline across the view.
pub fn outline_points(pts: &[V3], radii: Option<&[f64]>, aim: &Aim) -> Vec<V3> {
	let ahead = t::normalize(t::sub(aim.look_at, aim.position));
	let mut right = t::cross(ahead, [0.0, 1.0, 0.0]);
	if t::length_sq(right) < 1e-9 {
		right = [1.0, 0.0, 0.0];
	}
	let right = t::normalize(right);
	let across = [right, t::normalize(t::cross(right, ahead))];
	let mut out = Vec::new();
	for (i, p) in pts.iter().enumerate() {
		let r = radii.and_then(|r| r.get(i)).copied().unwrap_or(0.0);
		if r > 0.0 {
			for e in across {
				for s in [1.0, -1.0] {
					out.push(t::add_scaled(*p, e, s * r));
				}
			}
		} else {
			out.push(*p);
		}
	}
	out
}

/// `subjectView`: { inFrame, hidden } of one subject through the shot camera; `fov` the vertical field in radians.
pub fn subject_view(s: &Subject, aim: &Aim, fov: f64, aspect: f64, props: &[Prop]) -> Result<(f64, f64), String> {
	let Some(b) = &s.bounds else { return Ok((0.0, 0.0)) };
	let lens = Lens::looking(fov * 180.0 / math::PI, aspect, 0.01, 10000.0, aim.position, aim.look_at);
	let pts = match &s.radii {
		Some(r) => outline_points(&s.raw, Some(r), aim),
		None => body_points(&s.posed, b),
	};
	let inside = pts.iter().map(|p| lens.project(*p)).filter(|q| q[0].abs() <= 1.0 && q[1].abs() <= 1.0 && q[2] >= -1.0 && q[2] <= 1.0).count();
	let hidden = occlusion(&s.id, aim.position, &body_points(&s.posed, b), props)?.share;
	Ok((round3(inside as f64 / pts.len() as f64), round3(hidden)))
}

/// `shotCamera` from a camera key's framing { pos, yaw, pitch }: position and aim one metre along the view.
pub fn shot_camera_of(pos: V3, yaw: f64, pitch: f64) -> (V3, V3) {
	(pos, [pos[0] - math::sin(yaw) * math::cos(pitch), pos[1] + math::sin(pitch), pos[2] - math::cos(yaw) * math::cos(pitch)])
}

/// `screenOf` of one subject: x across the shot's screen (-1..1) when known, and depth along the aim.
fn screen_row(id: &str, mid: Option<V3>, spot: V3, aim: &Aim, vfov: Option<f64>, aspect: f64) -> Value {
	let a = t::sub(aim.look_at, aim.position);
	let len = math::hypot3(a[0], a[1], a[2]);
	let len = if len == 0.0 || len.is_nan() { 1.0 } else { len };
	let f = [a[0] / len, a[1] / len, a[2] / len];
	let flat = math::hypot(f[0], f[2]);
	let right = if flat > GEO_EPS { Some([-f[2] / flat, 0.0, f[0] / flat]) } else { None };
	let aspect = if aspect != 0.0 && !aspect.is_nan() { aspect } else { 16.0 / 9.0 };
	let half = match (vfov, right) {
		(Some(v), Some(_)) if v != 0.0 && !v.is_nan() => Some(math::tan(v / 2.0) * aspect),
		_ => None,
	};
	let p = mid.unwrap_or([spot[0], spot[1] + 0.9, spot[2]]);
	let d = t::sub(p, aim.position);
	let depth = d[0] * f[0] + d[1] * f[1] + d[2] * f[2];
	let mut fields = vec![("id", Value::str(id))];
	if let (true, Some(h), Some(r)) = (depth > GEO_EPS, half, right) {
		if h != 0.0 && !h.is_nan() {
			fields.push(("x", n(math::round(((d[0] * r[0] + d[2] * r[2]) / (depth * h)) * 100.0) / 100.0)));
		}
	}
	fields.push(("depthM", n(round3(depth))));
	Value::obj(fields)
}

/// `axisConsistency` over the shot rows.
fn axis_consistency(shots: &[Value]) -> Value {
	let mut by_pair: Vec<(String, Vec<String>)> = Vec::new();
	for shot in shots {
		let side = text(shot.get("cameraSide")).unwrap_or("");
		if side != "left" && side != "right" {
			continue;
		}
		let ids = shot.get("axisSubjectIds").or_else(|| shot.get("subjectIds")).and_then(Value::as_arr).unwrap_or(&[]);
		let key = ids.iter().map(|v| text(Some(v)).unwrap_or("").to_string()).collect::<Vec<_>>().join("|");
		match by_pair.iter_mut().find(|(k, _)| *k == key) {
			Some((_, sides)) => sides.push(side.to_string()),
			None => by_pair.push((key, vec![side.to_string()])),
		}
	}
	let compared: Vec<&Vec<String>> = by_pair.iter().map(|(_, s)| s).filter(|s| s.len() >= 2).collect();
	if compared.is_empty() {
		Value::Null
	} else {
		Value::Bool(compared.iter().all(|sides| sides.iter().all(|s| *s == sides[0])))
	}
}

/// `shotGeometryFacts` over what the glue gathered (see `call`, "measure.shotGeometry").
pub fn shot_geometry(p: &Value) -> Result<Value, String> {
	let cast: Vec<&Value> = p.get("cast").and_then(Value::as_arr).unwrap_or(&[]).iter().take(LIMIT_SUBJECTS).collect();
	let visible = spots(p.get("visible"));
	let props = props_of(p.get("props"));
	let aspect = num(p.get("aspect"));
	let subjects: Vec<Value> = cast.iter().map(|c| Value::obj(vec![("id", c.get("id").cloned().unwrap_or(Value::Null)), ("position", point_value(xyz_y0(Some(c)))), ("yawDeg", n(round3(num_or(c.get("rot"), 0.0))))])).collect();
	let mut pairs: Vec<(String, String, f64)> = Vec::new();
	for (i, a) in cast.iter().enumerate() {
		for b in &cast[i + 1..] {
			pairs.push((text(a.get("id")).unwrap_or("").to_string(), text(b.get("id")).unwrap_or("").to_string(), round3(math::hypot(num(b.get("x")) - num(a.get("x")), num(b.get("z")) - num(a.get("z"))))));
		}
	}
	sort_by_num(&mut pairs, |p, q| p.2 - q.2);
	pairs.truncate(LIMIT_PAIRS);
	let mut shots = Vec::new();
	for shot in p.get("shots").and_then(Value::as_arr).unwrap_or(&[]).iter().take(LIMIT_SHOTS) {
		let shot_id = shot.get("id").cloned().unwrap_or(Value::Null);
		let aim = if let Some(live) = aim_of(shot.get("live")) {
			Some(live)
		} else if let Some(f) = shot.get("framing").filter(|f| matches!(f, Value::Obj(_))) {
			let (position, look_at) = shot_camera_of(xyz(f.get("pos")), num(f.get("yaw")), num(f.get("pitch")));
			Some(Aim { position, look_at, yaw: None })
		} else {
			None
		};
		let Some(aim) = aim else {
			shots.push(Value::obj(vec![("shotId", shot_id), ("subjectIds", Value::Arr(vec![])), ("camera", Value::Null), ("cameraSide", Value::Null), ("occluders", Value::Arr(vec![]))]));
			continue;
		};
		let rows: Vec<&Value> = shot.get("subjects").and_then(Value::as_arr).unwrap_or(&[]).iter().collect();
		let primary = spots(shot.get("subjects"));
		let named = shot.get("named").and_then(Value::as_bool) == Some(true);
		let rest: Vec<Spot> = visible.iter().filter(|v| !primary.iter().any(|s| s.id == v.id)).cloned().collect();
		let pair = axis_order(primary.clone(), rest, named, aim.position);
		let mut fields = vec![("shotId", shot_id), ("subjectIds", Value::Arr(primary.iter().map(|s| Value::str(s.id.clone())).collect()))];
		if let Some(frame) = shot.get("frame") {
			fields.push(("frame", frame.clone()));
		}
		if primary.len() != pair.len() {
			fields.push(("axisSubjectIds", Value::Arr(pair.iter().map(|s| Value::str(s.id.clone())).collect())));
		}
		fields.push(("camera", Value::obj(vec![("position", point_value(aim.position)), ("lookAt", point_value(aim.look_at))])));
		let side = if pair.len() == 2 { side_of_axis([pair[0].x, 0.0, pair[0].z], [pair[1].x, 0.0, pair[1].z], aim.position) } else { None };
		fields.push(("cameraSide", side.map_or(Value::Null, Value::str)));
		let moving = shot.get("props").map(|v| props_of(Some(v)));
		let blockers = moving.as_deref().unwrap_or(&props);
		let mut occluders = Vec::new();
		for row in &rows {
			let s = subject_of(row);
			let occ = occlusion_of(&s, aim.position, blockers)?;
			if occ.hidden {
				occluders.extend(occ.by.iter().map(|(id, _)| Value::obj(vec![("subjectId", Value::str(s.id.clone())), ("byObjectId", Value::str(id.clone()))])));
			}
		}
		occluders.truncate(LIMIT_OCCLUDERS);
		fields.push(("occluders", Value::Arr(occluders)));
		if !rows.is_empty() {
			// the live camera's lens (the glue's focal length turned to a field), else the first key's fovDeg
			let vfov = if shot.get("live").is_some_and(|l| !l.is_null()) {
				shot.get("vfov").and_then(Value::as_f64)
			} else {
				shot.get("fovDeg").and_then(Value::as_f64).filter(|f| f.is_finite()).map(|f| f * math::PI / 180.0)
			};
			let screen = rows
				.iter()
				.map(|row| {
					let mid = aabb_of(row.get("bounds")).map(|b| [(b.min[0] + b.max[0]) / 2.0, (b.min[1] + b.max[1]) / 2.0, (b.min[2] + b.max[2]) / 2.0]);
					let spot = [num_or(row.get("x"), 0.0), num_or(row.get("y"), 0.0), num_or(row.get("z"), 0.0)];
					screen_row(text(row.get("id")).unwrap_or(""), mid, spot, &aim, vfov, aspect)
				})
				.collect();
			fields.push(("screen", Value::Arr(screen)));
		}
		shots.push(Value::obj(fields));
	}
	let consistent = axis_consistency(&shots);
	Ok(Value::obj(vec![
		("subjects", Value::Arr(subjects)),
		("pairs", Value::Arr(pairs.into_iter().map(|(a, b, d)| Value::obj(vec![("a", Value::Str(a)), ("b", Value::Str(b)), ("distanceM", n(d))])).collect())),
		("shots", Value::Arr(shots)),
		("axisConsistent", consistent),
	]))
}
/// `point(p)`: rounded to the millimetre.
fn point_value(p: V3) -> Value {
	obj_xyz([round3(p[0]), round3(p[1]), round3(p[2])])
}

// ------------------------------------------------------------------------------------------------ projectSubject

const SIZES: [(&str, f64); 7] = [("extreme close-up", 2.8), ("close-up", 1.6), ("medium close-up", 1.15), ("medium shot", 0.8), ("medium-wide shot", 0.52), ("wide shot", 0.3), ("extreme wide shot", 0.0)];

/// The screen box of projected points: (min, max) per axis.
fn screen_box(pts: &[V3]) -> Spans {
	std::array::from_fn(|a| (js_min(pts.iter().map(|p| p[a])), js_max(pts.iter().map(|p| p[a]))))
}
fn spans_value(s: &Spans) -> Value {
	let axis = |k: usize| Value::obj(vec![("min", n(s[k].0)), ("max", n(s[k].1))]);
	Value::obj(vec![("x", axis(0)), ("y", axis(1)), ("z", axis(2))])
}

/// The answer of `projectSubject`.
pub struct Projected {
	pub screen: Spans,
	pub fraction: f64,
	pub size: &'static str,
	pub behind: bool,
	pub clipped: bool,
}
impl Projected {
	fn value(&self) -> Value {
		Value::obj(vec![
			("screenBounds", spans_value(&self.screen)),
			(
				"checks",
				Value::obj(vec![("coverage", Value::str("same-frame-subject-bounds-projection")), ("screenFraction", n(self.fraction)), ("derivedSize", Value::str(self.size)), ("behindCamera", Value::Bool(self.behind)), ("clipped", Value::Bool(self.clipped))]),
			),
		])
	}
}

/// studio-agent-commands.js `projectSubject`: where the points land through the camera; `fov` in radians.
pub fn project_subject(pts: &[V3], aim: &Aim, fov: f64, aspect: f64) -> Result<Projected, String> {
	let direction = t::sub(aim.look_at, aim.position);
	let q = if math::hypot(direction[0], direction[2]) < 1e-10 {
		let sign = if direction[1] > 0.0 {
			1.0
		} else if direction[1] < 0.0 {
			-1.0
		} else {
			direction[1]
		};
		t::q_from_euler([sign * math::PI / 2.0, aim.yaw.unwrap_or(0.0), 0.0], Order::Yxz)
	} else {
		look_quaternion(aim.position, aim.look_at)
	};
	let lens = Lens::new(fov / DEG, aspect, 0.01, 10000.0, aim.position, q);
	let screen: Vec<V3> = pts.iter().map(|p| lens.project(*p)).collect();
	let bounds = screen_box(&screen);
	let behind = pts.iter().any(|p| t::dot(t::sub(*p, aim.position), direction) <= 0.0);
	let fraction = (bounds[1].1 - bounds[1].0) / 2.0;
	let size = SIZES.iter().find(|(_, threshold)| fraction >= *threshold).map(|(s, _)| *s).ok_or("Cannot read properties of undefined (reading '0')")?;
	let clipped = behind || screen.iter().any(|p| p[0].abs() > 1.0 || p[1].abs() > 1.0 || p[2] < -1.0 || p[2] > 1.0);
	Ok(Projected { screen: bounds, fraction, size, behind, clipped })
}

/// studio-agent-commands.js `geometry` of an object at its own channels: the eight corners of its turned box.
pub fn box_corners(e: &Value) -> Vec<V3> {
	let q = t::q_from_euler([num(e.get("rotX")) * DEG, num(e.get("rot")) * DEG, num(e.get("rotZ")) * DEG], Order::Xyz);
	let w = num(e.path(&["footprint", "width"])) * num(e.get("scaleX")) / 2.0;
	let d = num(e.path(&["footprint", "depth"])) * num(e.get("scaleZ")) / 2.0;
	let h = num(e.get("height")) * num(e.get("scaleY"));
	let at = xyz_y0(Some(e));
	let mut out = Vec::new();
	for x in [-w, w] {
		for y in [0.0, h] {
			for z in [-d, d] {
				out.push(t::add(t::apply_quat([x, y, z], q), at));
			}
		}
	}
	out
}

/// studio-agent-commands.js `basisAxis`: the unit step of a relative placement, world +z / +x, the reference's facing
/// (`rot` degrees) or the camera's level aim, turned to `side`; None when the camera has no level aim.
pub fn basis_axis(p: &Value) -> Option<V3> {
	const EPS: f64 = 1e-8;
	let up = [0.0, 1.0, 0.0];
	let (forward, right) = match text(p.get("basis")) {
		Some("world") => ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
		Some("subject") => {
			let rot = num(p.get("rot"));
			let forward = [math::sin(rot * DEG), 0.0, math::cos(rot * DEG)];
			(forward, t::cross(forward, up))
		}
		_ => {
			let aim = aim_of(p.get("camera"))?;
			let mut forward = t::sub(aim.look_at, aim.position);
			forward[1] = 0.0;
			if t::length(forward) < EPS {
				return None;
			}
			let forward = t::normalize(forward);
			(forward, t::cross(forward, up))
		}
	};
	let side = text(p.get("side")).unwrap_or("");
	let axis = if side == "left" || side == "right" { right } else { forward };
	Some(t::scale(axis, if side == "left" || side == "behind" { -1.0 } else { 1.0 }))
}

// ------------------------------------------------------------------------------------------------ studio-relations.js

const SUPPORT_M: f64 = 0.02;
const NEAR_M: f64 = 1.0;
const SIDE_MARGIN: f64 = 0.02;
const MIN_OCCLUDED: f64 = 0.1;
const MIN_SHARE: f64 = 0.005;
const ROWS: usize = 40;

fn corners_of(b: &Aabb) -> Vec<V3> {
	let mut out = Vec::new();
	for x in [b.min[0], b.max[0]] {
		for y in [b.min[1], b.max[1]] {
			for z in [b.min[2], b.max[2]] {
				out.push([x, y, z]);
			}
		}
	}
	out
}

/// `landing`: { share, height, x } of a box in the picture.
fn landing(b: &Aabb, aim: &Aim, fov: f64, aspect: f64) -> Result<(f64, f64, f64), String> {
	let p = project_subject(&corners_of(b), aim, fov, aspect)?;
	if p.behind {
		return Ok((0.0, 0.0, 0.0));
	}
	let s = p.screen;
	let span = |lo: f64, hi: f64| max2(0.0, min2(hi, 1.0) - max2(lo, -1.0));
	let (w, h) = (s[0].1 - s[0].0, s[1].1 - s[1].0);
	let share = if w > 0.0 && h > 0.0 { (span(s[0].0, s[0].1) * span(s[1].0, s[1].1)) / (w * h) } else { 0.0 };
	Ok((if share < MIN_SHARE { 0.0 } else { min2(1.0, share) }, h / 2.0, (max2(s[0].0, -1.0) + min2(s[0].1, 1.0)) / 2.0))
}

fn overlaps_xz(a: &Aabb, b: &Aabb) -> bool {
	a.min[0] < b.max[0] && b.min[0] < a.max[0] && a.min[2] < b.max[2] && b.min[2] < a.max[2]
}
fn box_gap(a: &Aabb, b: &Aabb) -> f64 {
	let d: V3 = std::array::from_fn(|k| js_max([0.0, a.min[k] - b.max[k], b.min[k] - a.max[k]]));
	math::hypot3(d[0], d[1], d[2])
}

struct Row {
	id: String,
	label: String,
	b: Aabb,
	character: bool,
	subject: Option<Subject>,
}
fn rows_of(v: Option<&Value>) -> Vec<Row> {
	v.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter_map(|r| {
			let b = aabb_of(r.get("box"))?;
			let character = text(r.get("kind")) == Some("character");
			Some(Row { id: text(r.get("id")).unwrap_or("").to_string(), label: text(r.get("label")).unwrap_or("").to_string(), b, character, subject: if character { Some(subject_of(r)) } else { None } })
		})
		.collect()
}

/// `inViewIds`: every row any of which the camera sees.
pub fn in_view(p: &Value) -> Result<Value, String> {
	let Some(aim) = aim_of(p.get("camera")) else { return Ok(Value::Null) };
	let (fov, aspect) = (num(p.get("fov")), num(p.get("aspect")));
	let mut seen = Vec::new();
	for r in rows_of(p.get("rows")) {
		if landing(&r.b, &aim, fov, aspect)?.0 > 0.0 && !seen.iter().any(|s: &Value| s.as_str() == Some(&r.id)) {
			seen.push(Value::Str(r.id));
		}
	}
	Ok(Value::Arr(seen))
}

/// `studioRelations` over what the glue gathered (see `call`, "measure.relations").
pub fn relations(p: &Value) -> Result<Value, String> {
	let all = rows_of(p.get("rows"));
	let props = props_of(p.get("props"));
	let characters: Vec<&Row> = all.iter().filter(|r| r.character).collect();
	let mut occluded: Vec<(f64, String)> = Vec::new();
	let mut framed: Vec<String> = Vec::new();
	let mut support: Vec<String> = Vec::new();
	let mut side: Vec<String> = Vec::new();
	let mut near: Vec<(f64, String)> = Vec::new();
	for a in &all {
		let mut under: Vec<&Row> = all.iter().filter(|b| !std::ptr::eq(*b, a) && !b.character && overlaps_xz(&a.b, &b.b) && (a.b.min[1] - b.b.max[1]).abs() <= SUPPORT_M).collect();
		sort_by_num(&mut under, |p, q| q.b.max[1] - p.b.max[1]);
		if let Some(u) = under.first() {
			if a.b.min[1] > SUPPORT_M {
				support.push(format!("{} ON {}", a.label, u.label));
			}
		}
	}
	let mut seen: Vec<String> = Vec::new();
	for c in &characters {
		for o in all.iter().filter(|o| !std::ptr::eq(*o, *c)) {
			let mut key = [o.id.clone(), c.id.clone()];
			key.sort_by(|a, b| utf16_cmp(a, b));
			let key = key.join("|");
			if seen.contains(&key) {
				continue;
			}
			seen.push(key);
			let d = box_gap(&o.b, &c.b);
			if d < NEAR_M {
				near.push((d, format!("{} NEAR {} {}m", o.label, c.label, cc_doc::json::fmt_number(r2(d)))));
			}
		}
	}
	let mut camera = Value::Null;
	if let Some(cam) = p.get("camera").filter(|c| matches!(c, Value::Obj(_))) {
		let aim = aim_of(Some(cam)).ok_or("no camera")?;
		let (fov, aspect) = (num(p.get("fov")), num(p.get("aspect")));
		let mut land = Vec::new();
		for r in &all {
			land.push(landing(&r.b, &aim, fov, aspect)?);
		}
		let at = |r: &Row| land[all.iter().position(|x| x.id == r.id).unwrap_or(0)];
		let in_frame: Vec<Value> = all.iter().filter(|r| at(r).0 > 0.0).map(|r| Value::str(r.id.clone())).collect();
		let out_of_frame: Vec<Value> = all.iter().filter(|r| at(r).0 == 0.0).map(|r| Value::str(r.id.clone())).collect();
		let mut fields = vec![
			("position", cam.get("position").cloned().unwrap_or(Value::Null)),
			("lookAt", cam.get("lookAt").cloned().unwrap_or(Value::Null)),
			("focalMm", cam.get("focalMm").cloned().unwrap_or(Value::Null)),
			("inFrame", Value::Arr(in_frame.iter().take(24).cloned().collect())),
			("outOfFrame", Value::Arr(out_of_frame.iter().take(24).cloned().collect())),
		];
		if in_frame.len() > 24 {
			fields.push(("inFrameLeftOut", n((in_frame.len() - 24) as f64)));
		}
		if out_of_frame.len() > 24 {
			fields.push(("outOfFrameLeftOut", n((out_of_frame.len() - 24) as f64)));
		}
		camera = Value::obj(fields);
		for c in &characters {
			let here = at(c);
			framed.push(if here.0 > 0.0 { format!("{} IN_FRAME {} height {}", c.label, to_fixed_text(here.0, 2), to_fixed_text(here.1, 2)) } else { format!("{} OUT_OF_FRAME", c.label) });
			let occ = match &c.subject {
				Some(s) => occlusion(&c.id, aim.position, &body_points(&s.posed, &c.b), &props)?,
				None => Occlusion::default(),
			};
			let word = if occ.hidden { "OCCLUDED_BY" } else { "PARTLY_BEHIND" };
			for (id, share) in &occ.by {
				if let Some(o) = all.iter().find(|r| !r.character && r.id == *id) {
					if *share >= MIN_OCCLUDED {
						occluded.push((*share, format!("{} {word} {} {}%", c.label, o.label, cc_doc::json::fmt_number(math::round(100.0 * share)))));
					}
				}
			}
			if here.0 == 0.0 {
				continue;
			}
			for o in &all {
				let other = at(o);
				if std::ptr::eq(o, *c) || other.0 == 0.0 || (other.2 - here.2).abs() < SIDE_MARGIN {
					continue;
				}
				side.push(format!("{} {} {}", o.label, if other.2 < here.2 { "LEFT_OF" } else { "RIGHT_OF" }, c.label));
			}
		}
	}
	sort_by_num(&mut occluded, |a, b| b.0 - a.0);
	sort_by_num(&mut near, |a, b| a.0 - b.0);
	let rows: Vec<String> = occluded.into_iter().map(|x| x.1).chain(framed).chain(support).chain(near.into_iter().map(|x| x.1)).chain(side).collect();
	let mut fields = vec![("relations", Value::Arr(rows.iter().take(ROWS).map(|s| Value::str(s.clone())).collect()))];
	if rows.len() > ROWS {
		fields.push(("truncated", n((rows.len() - ROWS) as f64)));
	}
	fields.push(("characters", Value::Arr(characters.iter().take(24).map(|c| Value::obj(vec![("id", Value::str(c.id.clone())), ("bounds", aabb_value(&c.b))])).collect())));
	if characters.len() > 24 {
		fields.push(("charactersLeftOut", n((characters.len() - 24) as f64)));
	}
	fields.push(("entityIds", Value::Arr(all.iter().map(|r| Value::str(r.id.clone())).collect())));
	fields.push(("camera", camera));
	Ok(Value::obj(fields))
}

// ------------------------------------------------------------------------------------------------ studio-local-frame.js

fn object_quat(o: &Value) -> Q {
	t::q_from_euler([num_or(o.get("rotX"), 0.0) * DEG, num_or(o.get("rot"), 0.0) * DEG, num_or(o.get("rotZ"), 0.0) * DEG], Order::Xyz)
}
fn wrap_deg(a: f64) -> f64 {
	((a + 540.0) % 360.0 + 360.0) % 360.0 - 180.0
}
/// The XYZ Euler degrees of a turn, the spelling with the least pitch and roll.
fn euler_deg_of(q: Q) -> V3 {
	let m = t::compose([0.0; 3], q, [1.0, 1.0, 1.0]);
	let e = cc_view::camera::three_math::Euler::from_rotation_matrix(&cc_view::camera::three_math::Matrix4 { e: m }, cc_view::camera::three_math::EulerOrder::XYZ);
	let a = [e.x / DEG, e.y / DEG, e.z / DEG];
	let b = [wrap_deg(a[0] + 180.0), wrap_deg(180.0 - a[1]), wrap_deg(a[2] + 180.0)];
	if b[0].abs() + b[2].abs() < a[0].abs() + a[2].abs() - 1e-9 {
		b
	} else {
		a
	}
}
fn pos_of(e: &Value) -> V3 {
	[num(e.get("x")), num_or(e.get("y"), 0.0), num(e.get("z"))]
}
fn local_rot(v: Option<&Value>) -> V3 {
	match v.filter(|v| !v.is_null()) {
		Some(r) => [num(r.get("x")), num(r.get("y")), num(r.get("z"))],
		None => [0.0; 3],
	}
}

/// `localToWorld(parent, local)`: world = parent pivot + R_parent * local; orientation R_parent * R_local.
pub fn local_to_world(parent: &Value, local: &Value) -> (V3, V3) {
	let p = t::add(t::apply_quat(local_rot(local.get("position")), object_quat(parent)), pos_of(parent));
	let r = local_rot(local.get("rotationDeg"));
	let q = t::q_mul(object_quat(parent), t::q_from_euler([r[0] * DEG, r[1] * DEG, r[2] * DEG], Order::Xyz));
	(p, euler_deg_of(q))
}
/// `worldToLocal(parent, object)`.
pub fn world_to_local(parent: &Value, object: &Value) -> (V3, V3) {
	let inverse = t::q_invert(object_quat(parent));
	let p = t::apply_quat(t::sub(pos_of(object), pos_of(parent)), inverse);
	(p, euler_deg_of(t::q_mul(inverse, object_quat(object))))
}
fn frame_value((position, rotation): (V3, V3)) -> Value {
	Value::obj(vec![("position", obj_xyz(position)), ("rotationDeg", obj_xyz(rotation))])
}
/// `localTransformReadback(object, objects)` with the parent the glue found (None: none).
pub fn local_readback(object: &Value, parent: Option<&Value>) -> Value {
	let tidy = |v: f64| math::round(v * 1e4) / 1e4 + 0.0;
	let round = |p: V3| obj_xyz([tidy(p[0]), tidy(p[1]), tidy(p[2])]);
	if truthy(object.get("attach")) {
		return Value::obj(vec![("position", round(pos_of(object))), ("rotationDeg", round([num_or(object.get("rotX"), 0.0), num_or(object.get("rot"), 0.0), num_or(object.get("rotZ"), 0.0)]))]);
	}
	let Some(parent) = parent.filter(|p| matches!(p, Value::Obj(_))) else { return Value::Null };
	if truthy(parent.get("attach")) || truthy(object.get("path")) {
		return Value::Null;
	}
	let (position, rotation) = world_to_local(parent, object);
	Value::obj(vec![("position", round(position)), ("rotationDeg", round(rotation))])
}

// ------------------------------------------------------------------------------------------------ studio-export-framing.js

const RING: usize = 8;
/// The rims of the round primitives in their own frame: [height share, radius share].
fn outline_rims(renderer: &str) -> Option<&'static [[f64; 2]]> {
	match renderer {
		"cylinder" => Some(&[[0.0, 1.0], [1.0, 1.0]]),
		"cone" => Some(&[[0.0, 1.0], [1.0, 0.0]]),
		"sphere" => Some(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]),
		"capsule" => Some(&[[0.0, 0.0], [0.25, 1.0], [0.75, 1.0], [1.0, 0.0]]),
		_ => None,
	}
}
/// studio-export-framing.js `bodyPoints` of an object at its own channels (not attached, not routed, with a footprint).
pub fn export_outline(o: &Value) -> Vec<V3> {
	let w = num(o.path(&["footprint", "width"])) * num(o.get("scaleX")) / 2.0;
	let d = num(o.path(&["footprint", "depth"])) * num(o.get("scaleZ")) / 2.0;
	let h = num(o.get("height")) * num(o.get("scaleY"));
	let local: Vec<V3> = match outline_rims(text(o.get("renderer")).unwrap_or("")) {
		Some(rims) => rims
			.iter()
			.flat_map(|&[y, r]| {
				if r != 0.0 {
					(0..RING).map(|i| [w * r * math::cos(i as f64 * math::PI / 4.0), y * h, d * r * math::sin(i as f64 * math::PI / 4.0)]).collect::<Vec<_>>()
				} else {
					vec![[0.0, y * h, 0.0]]
				}
			})
			.collect(),
		None => {
			let mut v = Vec::new();
			for x in [-w, w] {
				for y in [0.0, h] {
					for z in [-d, d] {
						v.push([x, y, z]);
					}
				}
			}
			v
		}
	};
	let q = t::q_from_euler([num_or(o.get("rotX"), 0.0) * math::PI / 180.0, num_or(o.get("rot"), 0.0) * math::PI / 180.0, num_or(o.get("rotZ"), 0.0) * math::PI / 180.0], Order::Xyz);
	let at = [num(o.get("x")), num_or(o.get("y"), 0.0), num(o.get("z"))];
	local.into_iter().map(|p| t::add(t::apply_quat(p, q), at)).collect()
}

/// studio-export-framing.js `landing`: how a set of points lands in the camera.
pub fn export_landing(pts: &[V3], aim: &Aim, fov: f64, aspect: f64) -> Result<Value, String> {
	let forward = t::sub(aim.look_at, aim.position);
	let behind = pts.iter().filter(|p| t::dot(t::sub(**p, aim.position), forward) <= 0.0).count();
	if behind == pts.len() {
		return Ok(Value::obj(vec![("behind", Value::Bool(true)), ("cut", Value::Bool(true)), ("fraction", n(0.0)), ("screenFraction", n(0.0))]));
	}
	let p = project_subject(pts, aim, fov, aspect)?;
	if behind > 0 {
		return Ok(Value::obj(vec![("behind", Value::Bool(true)), ("cut", Value::Bool(true)), ("fraction", Value::Null), ("screenFraction", n(p.fraction))]));
	}
	let share = |(min, max): (f64, f64)| {
		if max - min > 1e-6 {
			max2(0.0, min2(1.0, max) - max2(-1.0, min)) / (max - min)
		} else if min.abs() <= 1.0 {
			1.0
		} else {
			0.0
		}
	};
	Ok(Value::obj(vec![("behind", Value::Bool(false)), ("cut", Value::Bool(p.clipped)), ("fraction", n(share(p.screen[0]) * share(p.screen[1]))), ("screenFraction", n(p.fraction))]))
}

// ------------------------------------------------------------------------------------------------ studio-lighting-check.js

/// `videoLuma`: a 0..255 luma as a video code value on the 16..235 scale, one decimal.
pub fn video_luma(luma: f64) -> f64 {
	to_fixed(16.0 + (219.0 * luma) / 255.0, 1)
}
const CRUSH: f64 = 3.0;
const READABLE_FRAME: f64 = 43.0;

/// `pixelBox`: a world box projected through the shot camera to a clamped pixel box (y up), or None off screen.
pub fn pixel_box(b: &Aabb, aim: &Aim, fov: f64, width: f64, height: f64) -> Option<[f64; 4]> {
	let aspect = width / height;
	let lens = Lens::looking((fov * 180.0) / math::PI, aspect, 0.01, 10000.0, aim.position, aim.look_at);
	let forward = t::sub(aim.look_at, aim.position);
	let corners: Vec<V3> = corners_of(b).into_iter().filter(|c| t::dot(t::sub(*c, aim.position), forward) > 0.0).map(|c| lens.project(c)).collect();
	if corners.is_empty() {
		return None;
	}
	let px = |ndc: f64, size: f64| math::round(((ndc + 1.0) / 2.0) * size);
	let x0 = px(js_min(corners.iter().map(|c| c[0])), width);
	let x1 = px(js_max(corners.iter().map(|c| c[0])), width) - 1.0;
	let y0 = px(js_min(corners.iter().map(|c| c[1])), height);
	let y1 = px(js_max(corners.iter().map(|c| c[1])), height) - 1.0;
	let c = [max2(0.0, x0), min2(width - 1.0, x1), max2(0.0, y0), min2(height - 1.0, y1)];
	if c[1] >= c[0] && c[3] >= c[2] {
		Some(c)
	} else {
		None
	}
}

/// `underFloor`: what is under a readability floor, or null.
pub fn under_floor(measured: &Value) -> Value {
	let body = video_luma(CRUSH);
	let frame_luma = num(measured.get("frameLuma"));
	let dark: Vec<Value> = measured
		.get("subjects")
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter(|row| row.get("luma").is_some_and(|l| !l.is_null()) && num(row.get("luma")) <= body)
		.map(|row| {
			let mut f = vec![("id", row.get("id").cloned().unwrap_or(Value::Null)), ("luma", row.get("luma").cloned().unwrap_or(Value::Null))];
			if let Some(a) = row.get("around").filter(|a| !a.is_null()) {
				f.push(("around", a.clone()));
			}
			Value::obj(f)
		})
		.collect();
	let frame = frame_luma < READABLE_FRAME;
	if !frame && dark.is_empty() {
		return Value::Null;
	}
	let mut f = vec![("floor", Value::obj(vec![("frame", n(READABLE_FRAME)), ("body", n(body))]))];
	if frame {
		f.push(("frameLuma", measured.get("frameLuma").cloned().unwrap_or(Value::Null)));
	}
	if !dark.is_empty() {
		f.push(("subjects", Value::Arr(dark)));
	}
	Value::obj(f)
}

// ------------------------------------------------------------------------------------------------ box-person-path.js

/// `pinRest` up to the rest it asks: Some(height) when the pin gives its own, else the posture and heading the rest is
/// asked for.
pub fn pin_rest(p: &Value) -> Result<Value, String> {
	let height = p.get("height");
	if let Some(h) = height.and_then(Value::as_f64).filter(|h| h.is_finite()) {
		return Ok(Value::obj(vec![("height", n(math::round(h * 100.0) / 100.0))]));
	}
	let character = p.get("character").cloned().unwrap_or(Value::Null);
	let before: &[Value] = p.get("before").and_then(Value::as_arr).unwrap_or(&[]);
	let posture = p
		.get("posture")
		.filter(|v| !v.is_null())
		.cloned()
		.or_else(|| before.iter().rev().find(|pin| truthy(pin.get("posture"))).and_then(|pin| pin.get("posture").cloned()))
		.or_else(|| character.get("posture").filter(|v| !v.is_null()).cloned())
		.unwrap_or(Value::str("stand"));
	let finite = |v: Option<&Value>| v.and_then(Value::as_f64).filter(|x| x.is_finite());
	let turn = |from: (f64, f64, f64), to: (f64, f64)| -> f64 {
		if to.0 != from.0 || to.1 != from.1 {
			math::atan2(to.0 - from.0, to.1 - from.1) * 180.0 / math::PI
		} else {
			from.2
		}
	};
	let start = p.get("start");
	let mut prev = (num(start.and_then(|s| s.get("x"))), num(start.and_then(|s| s.get("z"))), finite(character.get("rot")).unwrap_or(0.0));
	for pin in before {
		let (x, z) = (num(pin.get("x")), num(pin.get("z")));
		let heading = finite(pin.get("heading")).unwrap_or_else(|| turn(prev, (x, z)));
		prev = (x, z, heading);
	}
	// `turn(...) ?? character.rot ?? 0`: turn always answers a number, so the fallbacks never apply
	let faces = finite(p.get("facing")).unwrap_or_else(|| turn(prev, (num(p.get("x")), num(p.get("z")))));
	Ok(Value::obj(vec![("posture", posture), ("heading", n(faces))]))
}

// ------------------------------------------------------------------------------------------------ the methods

fn num_list(v: Option<&Value>) -> Option<Vec<f64>> {
	v.and_then(Value::as_arr).map(|r| r.iter().map(|x| num(Some(x))).collect())
}
fn bones_of(v: Option<&Value>) -> Vec<(usize, usize)> {
	v.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter_map(|pair| {
			let a = pair.as_arr()?;
			let (i, j) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?);
			(i >= 0.0 && j >= 0.0).then_some((i as usize, j as usize))
		})
		.collect()
}
/// One side of `interpenetration` as the glue hands it: `{ record, world }` for an object's body, `{ points, bones,
/// radii }` for a character, null for none.
fn piece_of(v: Option<&Value>) -> Result<Option<Piece>, String> {
	let Some(v) = v.filter(|v| matches!(v, Value::Obj(_))) else { return Ok(None) };
	if let Some(record) = v.get("record") {
		return Ok(contact_body(record, aabb_of(v.get("world")))?.map(Piece::Body));
	}
	let Some(pts) = v.get("points").and_then(Value::as_arr) else { return Ok(Some(Piece::Points { points: Vec::new(), bones: Vec::new(), radii: None })) };
	Ok(Some(Piece::Points { points: pts.iter().map(|p| xyz(Some(p))).collect(), bones: bones_of(v.get("bones")), radii: num_list(v.get("radii").filter(|r| !r.is_null())) }))
}
fn num_or_null(x: Option<f64>) -> Value {
	x.map_or(Value::Null, n)
}

/// One request: `method` and its `params`, answered as the result value. An error is `Err(text)`.
pub fn call(method: &str, p: &Value) -> Result<Value, String> {
	match method {
		"measure.segmentAabb" => Ok(Value::Bool(segment_intersects_aabb(xyz(p.get("p0")), xyz(p.get("p1")), &aabb_of(p.get("box")).ok_or("needs \"box\"")?))),
		"measure.sideOfAxis" => Ok(side_of_axis(xyz(p.get("a")), xyz(p.get("b")), xyz(p.get("p"))).map_or(Value::Null, Value::str)),
		"measure.axisOrder" => {
			let camera = xyz(p.get("camera"));
			let out = axis_order(spots(p.get("subjects")), spots(p.get("rest")), p.get("named").and_then(Value::as_bool) == Some(true), camera);
			Ok(Value::Arr(out.into_iter().map(|s| Value::Str(s.id)).collect()))
		}
		"measure.bodyPoints" => {
			let b = aabb_of(p.get("bounds")).ok_or("needs \"bounds\"")?;
			Ok(Value::Arr(body_points(&points(p.get("posed")), &b).into_iter().map(arr3).collect()))
		}
		"measure.occlusion" => {
			let s = subject_of(p.get("subject").unwrap_or(&Value::Null));
			Ok(occlusion_of(&s, xyz(p.get("eye")), &props_of(p.get("props")))?.value())
		}
		"measure.outlinePoints" => {
			let aim = aim_of(p.get("camera")).ok_or("needs \"camera\"")?;
			let radii = num_list(p.get("radii"));
			Ok(Value::Arr(outline_points(&points(p.get("points")), radii.as_deref(), &aim).into_iter().map(obj_xyz).collect()))
		}
		"measure.subjectView" => {
			let s = subject_of(p.get("subject").unwrap_or(&Value::Null));
			let aim = aim_of(p.get("camera")).ok_or("needs \"camera\"")?;
			let (in_frame, hidden) = subject_view(&s, &aim, num(p.get("fov")), num(p.get("aspect")), &props_of(p.get("props")))?;
			Ok(Value::obj(vec![("inFrame", n(in_frame)), ("hidden", n(hidden))]))
		}
		"measure.shotCamera" => {
			let f = p.get("framing").ok_or("needs \"framing\"")?;
			let (position, look_at) = shot_camera_of(xyz(f.get("pos")), num(f.get("yaw")), num(f.get("pitch")));
			Ok(Value::obj(vec![("position", f.get("pos").cloned().unwrap_or_else(|| obj_xyz(position))), ("lookAt", obj_xyz(look_at))]))
		}
		"measure.shotGeometry" => shot_geometry(p),
		"measure.contactBox" => Ok(match contact_body(p.get("record").unwrap_or(&Value::Null), aabb_of(p.get("world")))? {
			Some(body) => Value::obj(vec![("box", body.b.value()), ("solid", Value::Bool(body.solid.is_some()))]),
			None => Value::Null,
		}),
		"measure.interpenetration" => {
			let (a, b) = (piece_of(p.get("a"))?, piece_of(p.get("b"))?);
			Ok(num_or_null(interpenetration(a.as_ref(), b.as_ref(), &spans_of(p.get("boxA")), &spans_of(p.get("boxB")))))
		}
		"measure.topIn" => {
			let body = contact_body(p.get("record").unwrap_or(&Value::Null), aabb_of(p.get("world")))?;
			let body = match (body, MBox::of(p.get("box"))) {
				(Some(mut b), Some(given)) => {
					b.b = given;
					b
				}
				(Some(b), None) => b,
				(None, _) => return Ok(Value::Null),
			};
			let region = p.get("region");
			Ok(num_or_null(top_in(&body, xyz(region.and_then(|r| r.get("min"))), xyz(region.and_then(|r| r.get("max"))))))
		}
		"measure.projectSubject" => {
			let aim = aim_of(p.get("camera")).ok_or("needs \"camera\"")?;
			Ok(project_subject(&points(p.get("points")), &aim, num(p.get("fov")), num(p.get("aspect")))?.value())
		}
		"measure.boxCorners" => Ok(Value::Arr(box_corners(p.get("entity").unwrap_or(&Value::Null)).into_iter().map(obj_xyz).collect())),
		"measure.relations" => relations(p),
		"measure.inView" => in_view(p),
		"measure.localToWorld" => Ok(frame_value(local_to_world(p.get("parent").unwrap_or(&Value::Null), p.get("local").unwrap_or(&Value::Null)))),
		"measure.worldToLocal" => Ok(frame_value(world_to_local(p.get("parent").unwrap_or(&Value::Null), p.get("object").unwrap_or(&Value::Null)))),
		"measure.localReadback" => Ok(local_readback(p.get("object").unwrap_or(&Value::Null), p.get("parent"))),
		"measure.exportOutline" => Ok(Value::Arr(export_outline(p.get("object").unwrap_or(&Value::Null)).into_iter().map(obj_xyz).collect())),
		"measure.exportLanding" => {
			let aim = aim_of(p.get("camera")).ok_or("needs \"camera\"")?;
			export_landing(&points(p.get("points")), &aim, num(p.get("fov")), num(p.get("aspect")))
		}
		"measure.lightingBoxes" => {
			let aim = aim_of(p.get("camera")).ok_or("needs \"camera\"")?;
			let (fov, width, height) = (num(p.get("fov")), num(p.get("width")), num(p.get("height")));
			let rows = p.get("subjects").and_then(Value::as_arr).unwrap_or(&[]);
			Ok(Value::Arr(
				rows.iter()
					.map(|row| {
						let mut f = vec![("id", row.get("id").cloned().unwrap_or(Value::Null))];
						if let Some(b) = aabb_of(row.get("bounds")) {
							if let Some([x0, x1, y0, y1]) = pixel_box(&b, &aim, fov, width, height) {
								f.extend([("x0", n(x0)), ("y0", n(y0)), ("x1", n(x1)), ("y1", n(y1))]);
							}
						}
						Value::obj(f)
					})
					.collect(),
			))
		}
		"measure.underFloor" => Ok(under_floor(p)),
		"measure.pinRest" => pin_rest(p),
		"measure.basisAxis" => Ok(basis_axis(p).map_or(Value::Null, obj_xyz)),
		// the kernel view's shot camera as a studio camera: one metre along its view (-z turned by its quaternion)
		"measure.sessionCamera" => {
			let position = xyz(p.get("position"));
			let q = p.get("quaternion").and_then(Value::as_arr).unwrap_or(&[]);
			let direction = t::apply_quat([0.0, 0.0, -1.0], [num(q.first()), num(q.get(1)), num(q.get(2)), num(q.get(3))]);
			Ok(Value::obj(vec![("position", obj_xyz(position)), ("lookAt", obj_xyz(t::add(position, direction))), ("fov", n(num(p.get("fov")) * math::PI / 180.0))]))
		}
		other => Err(format!("\"{other}\" is not a fact method")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn close(a: f64, b: f64) -> bool {
		(a - b).abs() < 1e-9
	}
	fn v(text: &str) -> Value {
		parse(text).unwrap()
	}

	/// sightline.js entry: a segment through a unit box enters at its face; one beside it misses.
	#[test]
	fn entry_meets_the_box_face() {
		let b = MBox { pos: [0.0, 0.0, 0.0], r: IDENTITY, half: [0.5, 0.5, 0.5] };
		assert!(close(entry([-2.0, 0.5, 0.0], [2.0, 0.5, 0.0], &b).unwrap(), 0.375));
		assert!(entry([-2.0, 2.0, 0.0], [2.0, 2.0, 0.0], &b).is_none());
		// the eye inside the box enters at 0
		assert_eq!(entry([0.0, 0.5, 0.0], [0.0, 0.5, 0.0], &b), Some(0.0));
	}

	/// studio-geometry-facts.js segmentIntersectsAabb and sideOfAxis.
	#[test]
	fn segment_and_side() {
		let b = Aabb { min: [-1.0, 0.0, -1.0], max: [1.0, 2.0, 1.0] };
		assert!(segment_intersects_aabb([-3.0, 1.0, 0.0], [3.0, 1.0, 0.0], &b));
		assert!(!segment_intersects_aabb([-3.0, 3.0, 0.0], [3.0, 3.0, 0.0], &b));
		assert_eq!(side_of_axis([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.5]), Some("left"));
		assert_eq!(side_of_axis([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.5]), Some("right"));
		assert_eq!(side_of_axis([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.01, 0.0, 0.5]), Some("on-axis"));
		assert_eq!(side_of_axis([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.5]), None);
	}

	/// bodyPoints: no posed points gives the 27-point grid; close points are thinned to one.
	#[test]
	fn body_points_grid_and_thinning() {
		let b = Aabb { min: [0.0, 0.0, 0.0], max: [1.0, 1.8, 1.0] };
		assert_eq!(body_points(&[], &b).len(), 27);
		let kept = body_points(&[[0.0, 1.0, 0.0], [0.0, 1.05, 0.0], [0.0, 1.5, 0.0]], &b);
		assert_eq!(kept.len(), 2);
	}

	/// occlusionOf: a wall between the eye and a subject hides every point and names the wall; behind the eye it hides none.
	#[test]
	fn a_wall_hides_the_subject() {
		let wall = v(r#"{"id":"wall","record":{"id":"wall","renderer":"cube","x":0,"y":0,"z":2,"rot":0,"height":3,"footprint":{"width":4,"depth":0.2}}}"#);
		let props = props_of(Some(&Value::Arr(vec![wall])));
		let pts = [[0.0, 1.0, 4.0], [0.2, 1.5, 4.0]];
		let occ = occlusion("hero", [0.0, 1.5, 0.0], &pts, &props).unwrap();
		assert!(occ.hidden && close(occ.share, 1.0));
		assert_eq!(occ.by, vec![("wall".to_string(), 1.0)]);
		let clear = occlusion("hero", [0.0, 1.5, 3.0], &pts, &props).unwrap();
		assert!(!clear.hidden && clear.by.is_empty());
	}

	/// projectSubject: a box straight ahead sits inside the frame, one behind the camera is behind and clipped.
	#[test]
	fn project_subject_ahead_and_behind() {
		let aim = Aim { position: [0.0, 1.0, 5.0], look_at: [0.0, 1.0, 0.0], yaw: None };
		let box_ahead = corners_of(&Aabb { min: [-0.3, 0.0, -0.3], max: [0.3, 1.8, 0.3] });
		let p = project_subject(&box_ahead, &aim, 40.0 * DEG, 16.0 / 9.0).unwrap();
		assert!(!p.behind && !p.clipped && p.fraction > 0.3);
		let box_behind = corners_of(&Aabb { min: [-0.3, 0.0, 6.0], max: [0.3, 1.8, 7.0] });
		let q = project_subject(&box_behind, &aim, 40.0 * DEG, 16.0 / 9.0).unwrap();
		assert!(q.behind && q.clipped);
	}

	/// studio-local-frame.js: a child half a metre ahead of a parent turned 90 degrees stands half a metre along +x.
	#[test]
	fn local_frame_round_trip() {
		let parent = v(r#"{"x":1,"y":0,"z":0,"rotX":0,"rot":90,"rotZ":0}"#);
		let (p, r) = local_to_world(&parent, &v(r#"{"position":{"x":0,"y":0,"z":0.5},"rotationDeg":{"x":0,"y":45,"z":0}}"#));
		assert!(close(p[0], 1.5) && close(p[2], 0.0));
		assert!(close(r[1], 135.0) && close(r[0], 0.0));
		let child = v(&format!(r#"{{"x":{},"y":{},"z":{},"rotX":0,"rot":135,"rotZ":0}}"#, p[0], p[1], p[2]));
		let (lp, lr) = world_to_local(&parent, &child);
		assert!(close(lp[2], 0.5) && close(lr[1], 45.0));
	}

	/// pinRest: a given height is rounded; else the heading is the way the figure arrives at the pin.
	#[test]
	fn pin_rest_heading() {
		let given = pin_rest(&v(r#"{"height":0.456,"character":{}}"#)).unwrap();
		assert_eq!(given.get("height").and_then(Value::as_f64), Some(0.46));
		let asked = pin_rest(&v(r#"{"character":{"rot":10},"before":[],"start":{"x":0,"z":0},"x":1,"z":0}"#)).unwrap();
		assert!(close(asked.get("heading").and_then(Value::as_f64).unwrap(), 90.0));
		assert_eq!(asked.get("posture").and_then(Value::as_str), Some("stand"));
	}

	/// interpenetration: two capsule figures a metre apart do not touch; overlapping ones are inside each other.
	#[test]
	fn two_drawn_figures() {
		let a = Piece::Points { points: vec![[0.0, 1.0, 0.0]], bones: vec![], radii: Some(vec![0.2]) };
		let far = Piece::Points { points: vec![[1.0, 1.0, 0.0]], bones: vec![], radii: Some(vec![0.2]) };
		let near = Piece::Points { points: vec![[0.3, 1.0, 0.0]], bones: vec![], radii: Some(vec![0.2]) };
		let s: Spans = [(-1.0, 2.0), (0.0, 2.0), (-1.0, 1.0)];
		assert_eq!(interpenetration(Some(&a), Some(&far), &s, &s), Some(0.0));
		assert!(close(interpenetration(Some(&a), Some(&near), &s, &s).unwrap(), 0.1));
	}

	/// underFloor: a dark frame is named, a bright one with bright subjects answers null.
	#[test]
	fn under_floor_floors() {
		assert!(under_floor(&v(r#"{"frameLuma":60,"subjects":[{"id":"a","luma":90}]}"#)).is_null());
		let dark = under_floor(&v(r#"{"frameLuma":30,"subjects":[{"id":"a","luma":17,"around":40}]}"#));
		assert_eq!(dark.get("frameLuma").and_then(Value::as_f64), Some(30.0));
		assert_eq!(dark.path(&["floor", "body"]).and_then(Value::as_f64), Some(18.6));
	}
}

// ------------------------------------------------------------------------------------------------ export framing: joints, samples, spans (lane solver)

/// The export framing methods beside the outline and the landing (src/studio-export-framing.js `jointsAt`,
/// `exportSampleFrames`, `sampleSpans` and the summary `exportFraming` makes of its landings).
pub const EXPORT_METHODS: [&str; 4] = ["measure.exportJoints", "measure.exportSampleFrames", "measure.sampleSpans", "measure.exportSummary"];

/// `exportSampleFrames(lo, hi, n)`: up to n frames spread evenly over [lo, hi], both ends included, each once.
pub fn export_sample_frames(lo: f64, hi: f64, count: f64) -> Vec<f64> {
	if hi <= lo {
		return vec![lo];
	}
	let count = min2(count, hi - lo + 1.0);
	let mut out: Vec<f64> = Vec::new();
	let mut i = 0.0;
	while i < count {
		let f = math::round(lo + (i * (hi - lo)) / (count - 1.0));
		// a Set: SameValueZero
		if !out.iter().any(|g| *g == f || (g.is_nan() && f.is_nan())) {
			out.push(f);
		}
		i += 1.0;
	}
	out
}

/// `sampleSpans(frames, flags)`: [first, last] of the sampled frames whose flag is set, consecutive samples joined.
pub fn sample_spans(frames: &[f64], flags: &[bool]) -> Vec<[f64; 2]> {
	let mut spans: Vec<[f64; 2]> = Vec::new();
	for (i, frame) in frames.iter().enumerate() {
		if !flags.get(i).copied().unwrap_or(false) {
			continue;
		}
		if i > 0 && flags.get(i - 1).copied().unwrap_or(false) {
			if let Some(last) = spans.last_mut() {
				last[1] = *frame;
			}
		} else {
			spans.push([*frame, *frame]);
		}
	}
	spans
}

/// `jointsAt` at each of `frames`: the take's world joints (fk of its frame, clamped to the take, through the rig of
/// `model`), scaled by the body's `size` and turned about +Y by the character's `rot` (degrees) to its place; a joint
/// fk sets no point for is None.
pub fn export_joints(model: &str, frames: &[f64], frame_count: f64, bones: usize, rot: &[f64], hips: &[f64], place: V3, turn_deg: f64, size: f64) -> Vec<Vec<Option<V3>>> {
	let Some(sk) = cc_pose::m::motion3_rigs_index::skeleton_for_typed(model) else { return frames.iter().map(|_| Vec::new()).collect() };
	let t = turn_deg * math::PI / 180.0;
	let (c, s) = (math::cos(t), math::sin(t));
	frames
		.iter()
		.map(|f| {
			let ff = max2(0.0, min2(frame_count - 1.0, math::round(*f))) as usize;
			// subarray past the end gives fewer numbers: a missing one reads NaN
			let at = |list: &[f64], i: usize| list.get(i).copied().unwrap_or(f64::NAN);
			let quats: Vec<Option<[f64; 4]>> = (0..bones).map(|b| Some([0, 1, 2, 3].map(|k| at(rot, (ff * bones + b) * 4 + k)))).collect();
			let h = [0, 1, 2].map(|k| at(hips, ff * 3 + k));
			cc_pose::m::motion3_compiler_skeleton::fk_typed(&sk, &quats, h)
				.p
				.iter()
				.map(|joint| {
					joint.map(|j| {
						let p = if size == 1.0 { j } else { j.map(|v| v * size) };
						[place[0] + (c * p[0] + s * p[2]), place[1] + p[1], place[2] + (-s * p[0] + c * p[2])]
					})
				})
				.collect()
		})
		.collect()
}

fn frame_spans_value(spans: &[[f64; 2]]) -> Value {
	Value::Arr(spans.iter().map(|s| Value::Arr(vec![n(s[0]), n(s[1])])).collect())
}
/// JS truthiness of `row?.[key]`.
fn flag(row: &Value, key: &str) -> bool {
	truthy(row.get(key))
}
/// `lowest(rows, frames)`: [r2(least), its frame] over the rows that are not null, compared against the rounded best.
fn lowest(rows: &[Option<f64>], frames: &[f64]) -> Value {
	let mut best: Option<(f64, f64)> = None;
	for (i, row) in rows.iter().enumerate() {
		if let Some(row) = row {
			if best.is_none_or(|b| *row < b.0) {
				best = Some((math::round(row * 100.0) / 100.0, frames.get(i).copied().unwrap_or(f64::NAN)));
			}
		}
	}
	best.map_or(Value::Null, |(v, f)| Value::Arr(vec![n(v), n(f)]))
}
/// A landing's `fraction` as `row?.fraction ?? null`.
fn fraction_of(row: &Value) -> Option<f64> {
	row.get("fraction").filter(|f| !f.is_null()).map(|f| num(Some(f)))
}

/// What `exportFraming` answers from its landings: `frames` the sampled frames, `camera` and `shotIds` as the glue
/// found them, `body` the character's landing a frame, `parts` { part: landings } in the order to report, `objects`
/// [{ id, name, rows: landing or null a frame }].
pub fn export_summary(p: &Value) -> Value {
	let frames: Vec<f64> = p.get("frames").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|f| num(Some(f))).collect();
	let rows = |v: Option<&Value>| v.and_then(Value::as_arr).unwrap_or(&[]).to_vec();
	let spans = |rows: &[Value], key: &str| sample_spans(&frames, &rows.iter().map(|r| flag(r, key)).collect::<Vec<_>>());
	let body = rows(p.get("body"));
	let fractions: Vec<f64> = body.iter().map(|r| num(r.get("screenFraction"))).collect();
	let r2 = |v: f64| math::round(v * 100.0) / 100.0;
	let mut character = vec![
		("id", p.get("characterId").cloned().unwrap_or(Value::Null)),
		("screenFraction", Value::Arr(vec![n(r2(js_min(fractions.iter().copied()))), n(r2(js_max(fractions.iter().copied())))])),
		("inFrame", lowest(&body.iter().map(fraction_of).collect::<Vec<_>>(), &frames)),
	];
	let behind = spans(&body, "behind");
	if !behind.is_empty() {
		character.push(("behindCamera", frame_spans_value(&behind)));
	}
	let cut: Vec<(String, Value)> = p
		.get("parts")
		.and_then(Value::as_obj)
		.unwrap_or(&[])
		.iter()
		.filter_map(|(part, list)| {
			let s = spans(list.as_arr().unwrap_or(&[]), "cut");
			(!s.is_empty()).then(|| (part.clone(), frame_spans_value(&s)))
		})
		.collect();
	if !cut.is_empty() {
		character.push(("cut", Value::Obj(cut)));
	}
	let objects = rows(p.get("objects"))
		.iter()
		.map(|o| {
			let list = rows(o.get("rows"));
			let out = sample_spans(&frames, &list.iter().map(|r| !r.is_null() && fraction_of(r) == Some(0.0)).collect::<Vec<_>>());
			let partly = sample_spans(&frames, &list.iter().map(|r| !r.is_null() && flag(r, "cut") && fraction_of(r) != Some(0.0)).collect::<Vec<_>>());
			let mut f = vec![
				("id", o.get("id").cloned().unwrap_or(Value::Null)),
				("name", o.get("name").cloned().unwrap_or(Value::Null)),
				("inFrame", lowest(&list.iter().map(fraction_of).collect::<Vec<_>>(), &frames)),
			];
			if !out.is_empty() {
				f.push(("out", frame_spans_value(&out)));
			}
			if !partly.is_empty() {
				f.push(("cut", frame_spans_value(&partly)));
			}
			Value::obj(f)
		})
		.collect();
	Value::obj(vec![
		("coverage", Value::str("sampled-export-camera-joints-and-object-outlines")),
		("camera", p.get("camera").cloned().unwrap_or(Value::Null)),
		("shotIds", p.get("shotIds").cloned().unwrap_or(Value::Arr(Vec::new()))),
		("sampledFrames", Value::Arr(frames.iter().map(|f| n(*f)).collect())),
		("character", Value::obj(character)),
		("objects", Value::Arr(objects)),
	])
}

/// One export framing request (see `EXPORT_METHODS`).
pub fn call_export(method: &str, p: &Value) -> Result<Value, String> {
	let list = |k: &str| -> Vec<f64> { p.get(k).and_then(Value::as_arr).unwrap_or(&[]).iter().map(|x| num(Some(x))).collect() };
	match method {
		"measure.exportSampleFrames" => Ok(Value::Arr(export_sample_frames(num(p.get("lo")), num(p.get("hi")), num_or(p.get("n"), 24.0)).into_iter().map(n).collect())),
		"measure.sampleSpans" => {
			let flags: Vec<bool> = p.get("flags").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|f| truthy(Some(f))).collect();
			Ok(frame_spans_value(&sample_spans(&list("frames"), &flags)))
		}
		"measure.exportJoints" => {
			let model = text(p.get("model")).ok_or("exportJoints needs \"model\"")?;
			let c = p.get("character");
			let place = [num_or(c.and_then(|c| c.get("x")), 0.0), num_or(c.and_then(|c| c.get("y")), 0.0), num_or(c.and_then(|c| c.get("z")), 0.0)];
			let joints = export_joints(model, &list("frames"), num(p.get("frameCount")), num(p.get("bones")) as usize, &list("rot"), &list("hips"), place, num_or(c.and_then(|c| c.get("rot")), 0.0), num(p.get("size")));
			Ok(Value::Arr(joints.into_iter().map(|frame| Value::Arr(frame.into_iter().map(|j| j.map_or(Value::Null, arr3)).collect())).collect()))
		}
		"measure.exportSummary" => Ok(export_summary(p)),
		other => Err(format!("\"{other}\" is not an export framing method")),
	}
}

#[cfg(test)]
mod export_tests {
	use super::*;
	use cc_doc::json::parse;

	/// The cases of test/bus/verify-export-framing.mjs for the sampling and the spans.
	#[test]
	fn samples_and_spans() {
		let f = export_sample_frames(0.0, 47.0, 24.0);
		assert_eq!(f.len(), 24);
		assert_eq!(&f[..2], &[0.0, 2.0]);
		assert_eq!(f.last(), Some(&47.0));
		assert_eq!(export_sample_frames(5.0, 5.0, 24.0), vec![5.0]);
		assert_eq!(export_sample_frames(0.0, 3.0, 24.0), vec![0.0, 1.0, 2.0, 3.0]);
		assert_eq!(sample_spans(&[0.0, 10.0, 20.0, 30.0, 40.0], &[true, true, false, true, false]), vec![[0.0, 10.0], [30.0, 30.0]]);
		assert!(sample_spans(&[0.0, 10.0], &[false, false]).is_empty());
	}

	/// jointsAt: the rest pose of the X Bot turned 90 degrees stands its hips at the place, its head straight above.
	#[test]
	fn joints_turn_about_y() {
		let sk = cc_pose::m::motion3_rigs_index::skeleton_for_typed("x-bot-tpose").expect("the shipped rig");
		let bones = sk.names.len();
		let rot: Vec<f64> = (0..bones).flat_map(|_| [0.0, 0.0, 0.0, 1.0]).collect();
		let hips = [0.0, 1.0, 0.0];
		let j = export_joints("x-bot-tpose", &[0.0, 7.0], 1.0, bones, &rot, &hips, [2.0, 0.0, 3.0], 90.0, 1.0);
		assert_eq!(j.len(), 2);
		let h = sk.idx("Hips").unwrap();
		let at = j[1][h].unwrap();
		assert!((at[0] - 2.0).abs() < 1e-12 && (at[1] - 1.0).abs() < 1e-12 && (at[2] - 3.0).abs() < 1e-12);
	}

	/// The summary: the least body share with its frame, cut parts by span, an object out over its last two samples.
	#[test]
	fn summary_shape() {
		let p = parse(r#"{"characterId":"c","camera":"studio","shotIds":[],"frames":[0,10,20],
			"body":[{"behind":false,"cut":false,"fraction":1,"screenFraction":0.31},{"behind":false,"cut":true,"fraction":0.876,"screenFraction":0.4},{"behind":false,"cut":false,"fraction":1,"screenFraction":0.3}],
			"parts":{"head":[{"cut":false},{"cut":true},{"cut":true}],"hand_l":[{"cut":false},{"cut":false},{"cut":false}]},
			"objects":[{"id":"cup","name":"Cup","rows":[{"cut":false,"fraction":1},{"cut":true,"fraction":0},null]}]}"#)
		.unwrap();
		let s = export_summary(&p);
		assert_eq!(s.path(&["character", "screenFraction"]), Some(&parse("[0.3,0.4]").unwrap()));
		assert_eq!(s.path(&["character", "inFrame"]), Some(&parse("[0.88,10]").unwrap()));
		assert_eq!(s.path(&["character", "cut"]), Some(&parse(r#"{"head":[[10,20]]}"#).unwrap()));
		assert!(s.path(&["character", "behindCamera"]).is_none());
		let cup = &s.get("objects").and_then(Value::as_arr).unwrap()[0];
		assert_eq!(cup.get("out"), Some(&parse("[[10,10]]").unwrap()));
		assert!(cup.get("cut").is_none());
		assert_eq!(cup.get("inFrame"), Some(&parse("[0,10]").unwrap()));
	}
}
