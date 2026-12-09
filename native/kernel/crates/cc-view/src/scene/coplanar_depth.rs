//! Port of `src/coplanar-depth.js` (247 lines at 251d40bb). The JS is the specification (PORT-screen.md): same
//! inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Depth ranks for coplanar faces of scene-object primitives: parts whose same-facing faces lie in one plane (or
//! closer than the depth buffer resolves at the room's far plane) fight in the depth test; the later-made part is
//! pulled toward the camera by a polygon offset of its rank (props.jsx `depthRankProps`, shared-sculpt.js
//! `tintSculpt`). `coplanarConflicts` names the shared planes for a receipt.
//!
//! Per-kind code of the JS (the face tables of cube, cylinder, cone and plane) is ported as it is (rules 1, 2).

use super::js::to_number;
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;
/// Planes closer than this are one plane.
const PLANE_EPS: f64 = 1e-3;
/// The smallest depth step a 24-bit depth buffer resolves at the room's far plane (WORLD_SCALES.room.cameraFar 100,
/// near 0.1): `cameraFar ** 2 / (0.1 * 2 ** 24)`.
const DEPTH_GAP: f64 = 100.0 * 100.0 / (0.1 * 16_777_216.0);
/// Normals this aligned (cosine) face the same way.
const NORMAL_DOT: f64 = 0.9999;
/// The lowest a camera's lens is put: a level face below it is seen from above only.
const CAMERA_FLOOR: f64 = 0.1;
/// Overlap shallower than this is two faces touching along an edge.
const OVERLAP_EPS: f64 = 1e-4;
/// JS `MAX_DEPTH_RANK`: a deeper chain shares the top rank.
pub const MAX_DEPTH_RANK: f64 = 6.0;
const MAX_RANK: u32 = 6;

#[derive(Clone, Copy)]
struct FaceSpec {
	axis: usize,
	side: f64,
	at: f64,
	flat: bool,
}

const fn face(axis: usize, side: f64, at: f64) -> FaceSpec {
	FaceSpec { axis, side, at, flat: false }
}

const BOX_FACES: [FaceSpec; 6] = [face(0, 1.0, 0.5), face(0, -1.0, -0.5), face(1, 1.0, 1.0), face(1, -1.0, 0.0), face(2, 1.0, 0.5), face(2, -1.0, -0.5)];
const CAP_TOP: FaceSpec = face(1, 1.0, 1.0);
const CAP_BASE: FaceSpec = face(1, -1.0, 0.0);
const CYLINDER_FACES: [FaceSpec; 2] = [CAP_TOP, CAP_BASE];
const CONE_FACES: [FaceSpec; 1] = [CAP_BASE];
// 2x2, a hair above the floor, drawn double-sided
const PLANE_FACES: [FaceSpec; 2] = [FaceSpec { axis: 1, side: 1.0, at: 0.004, flat: true }, FaceSpec { axis: 1, side: -1.0, at: 0.004, flat: true }];

/// JS `FACES_BY_KIND[kind]`.
fn faces_by_kind(kind: &str) -> Option<&'static [FaceSpec]> {
	match kind {
		"cube" => Some(&BOX_FACES),
		"cylinder" => Some(&CYLINDER_FACES),
		"cone" => Some(&CONE_FACES),
		"plane" => Some(&PLANE_FACES),
		_ => None,
	}
}

// Local centre of the box the faces live on, per axis (x/z centred, y from 0).
const MID: [f64; 3] = [0.0, 0.5, 0.0];
const HALF: [f64; 3] = [0.5, 0.5, 0.5];
const PLANE_HALF: [f64; 3] = [1.0, 0.0, 1.0];

type V3 = [f64; 3];

struct Face {
	n: V3,
	c: V3,
	u: V3,
	v: V3,
	hu: f64,
	hv: f64,
}

struct Shape {
	faces: Vec<Face>,
	min: V3,
	max: V3,
}

fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// `(v ?? 0) * DEG`.
fn angle(v: Option<&Value>) -> f64 {
	match v {
		None | Some(Value::Null) => 0.0,
		Some(x) => to_number(x) * DEG,
	}
}

/// `v ?? fallback`, then `Number.isFinite`: None for anything but a finite number.
fn finite_or(v: Option<&Value>, fallback: f64) -> Option<f64> {
	match v {
		None | Some(Value::Null) => Some(fallback),
		Some(Value::Num(n)) if n.is_finite() => Some(*n),
		_ => None,
	}
}

/// three.js `Matrix4.makeRotationFromEuler` (order XYZ): the rotation's columns, where local x, y, z point.
fn rotation_columns(x: f64, y: f64, z: f64) -> [V3; 3] {
	let (a, b) = (math::cos(x), math::sin(x));
	let (c, d) = (math::cos(y), math::sin(y));
	let (e, f) = (math::cos(z), math::sin(z));
	let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
	[[c * e, af + be * d, bf - ae * d], [-c * f, ae - bf * d, be + af * d], [d, -b * c, a * c]]
}

/// JS `facesOf(object)`: the world-space rectangular faces of one object, or None when it has none.
fn faces_of(object: &Value) -> Option<Shape> {
	if !matches!(object, Value::Obj(_)) {
		return None;
	}
	let kind = match object.get("renderer").filter(|v| !v.is_null()) {
		Some(v) => v,
		None => object.get("kind").unwrap_or(&Value::Null),
	};
	let table = faces_by_kind(kind.as_str()?)?;
	if truthy(object.get("attach")) || object.get("hidden") == Some(&Value::Bool(true)) {
		return None;
	}
	let axes = rotation_columns(angle(object.get("rotX")), angle(object.get("rot")), angle(object.get("rotZ")));
	let scale = [finite_or(object.get("scaleX"), 1.0)?, finite_or(object.get("scaleY"), 1.0)?, finite_or(object.get("scaleZ"), 1.0)?];
	let pos = [finite_or(object.get("x"), 0.0)?, finite_or(object.get("y"), 0.0)?, finite_or(object.get("z"), 0.0)?];
	if !axes[0].iter().all(|v| v.is_finite()) {
		return None;
	}
	let mut faces = Vec::with_capacity(table.len());
	for spec in table {
		let a = spec.axis;
		let u = (a + 1) % 3;
		let v = (a + 2) % 3;
		// a mirrored scale turns the outward normal around with it
		let flip = spec.side * if scale[a] < 0.0 { -1.0 } else { 1.0 };
		let half = if spec.flat { PLANE_HALF } else { HALF };
		let mut centre = [0.0; 3];
		for i in 0..3 {
			let local = if i == a { spec.at } else if spec.flat { 0.0 } else { MID[i] };
			for k in 0..3 {
				centre[k] += axes[i][k] * local * scale[i];
			}
		}
		faces.push(Face {
			n: [axes[a][0] * flip, axes[a][1] * flip, axes[a][2] * flip],
			c: [centre[0] + pos[0], centre[1] + pos[1], centre[2] + pos[2]],
			u: axes[u],
			v: axes[v],
			hu: half[u] * scale[u].abs(),
			hv: half[v] * scale[v].abs(),
		});
	}
	// world box of the faces, for the pair prefilter (Math.min / Math.max: a NaN spreads)
	let mut min = [f64::INFINITY; 3];
	let mut max = [f64::NEG_INFINITY; 3];
	for f in &faces {
		for k in 0..3 {
			let reach = f.u[k].abs() * f.hu + f.v[k].abs() * f.hv;
			min[k] = js_min(min[k], f.c[k] - reach);
			max[k] = js_max(max[k], f.c[k] + reach);
		}
	}
	Some(Shape { faces, min, max })
}

fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else {
		a.min(b)
	}
}

fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else {
		a.max(b)
	}
}

fn dot(p: &V3, q: &V3) -> f64 {
	p[0] * q[0] + p[1] * q[1] + p[2] * q[2]
}

fn sub(p: &V3, q: &V3) -> V3 {
	[p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

/// JS `overlaps(a, b)`: two rectangles in one plane overlap, by separating axes in the plane.
fn overlaps(a: &Face, b: &Face) -> bool {
	let rel = sub(&b.c, &a.c);
	for axis in [&a.u, &a.v, &b.u, &b.v] {
		let reach_a = dot(axis, &a.u).abs() * a.hu + dot(axis, &a.v).abs() * a.hv;
		let reach_b = dot(axis, &b.u).abs() * b.hu + dot(axis, &b.v).abs() * b.hv;
		if dot(axis, &rel).abs() >= reach_a + reach_b - OVERLAP_EPS {
			return false;
		}
	}
	true
}

/// JS `conflictingFaces(a, b)`: every face of a that shares a plane with a same-facing face of b and overlaps it.
fn conflicting_faces<'s>(a: &'s Shape, b: &Shape) -> Vec<&'s Face> {
	let mut found = Vec::new();
	for fa in &a.faces {
		for fb in &b.faces {
			if dot(&fa.n, &fb.n) <= NORMAL_DOT {
				continue;
			}
			let gap = dot(&fa.n, &sub(&fb.c, &fa.c));
			if gap.abs() > PLANE_EPS {
				continue;
			}
			if overlaps(fa, fb) {
				found.push(fa);
			}
		}
	}
	found
}

#[derive(Clone, Copy)]
struct Best {
	up: f64,
	top: f64,
}

/// JS `winner(a, b)`: 1 = b, -1 = a, 0 = neither (see coplanar-depth.js).
fn winner(a: &Shape, b: &Shape) -> i32 {
	// best[0] is the side 1, best[1] the side -1
	let mut best: [Option<Best>; 2] = [None, None];
	for fa in &a.faces {
		for fb in &b.faces {
			if dot(&fa.n, &fb.n) <= NORMAL_DOT {
				continue;
			}
			let gap = dot(&fa.n, &sub(&fb.c, &fa.c));
			// `Math.abs(gap) > DEPTH_GAP || !overlaps(...)`: a NaN gap goes on to the overlap test
			if gap.abs() > DEPTH_GAP || !overlaps(fa, fb) {
				continue;
			}
			if gap.abs() <= PLANE_EPS {
				return 1;
			}
			let side = if gap > 0.0 { 0 } else { 1 };
			if best[side].is_none_or(|b| fa.n[1] > b.up) {
				best[side] = Some(Best { up: fa.n[1], top: js_max(fa.c[1], fb.c[1]) });
			}
		}
	}
	match (best[0], best[1]) {
		(Some(_), None) => 1,
		(None, Some(_)) => -1,
		(None, None) => 0,
		(Some(p), Some(m)) => {
			let (upper, b) = if p.up > m.up { (1, p) } else { (-1, m) };
			if b.up > NORMAL_DOT && b.top < CAMERA_FLOOR {
				upper
			} else {
				0
			}
		}
	}
}

/// `a.min[k] > b.max[k] + eps || b.min[k] > a.max[k] + eps` on any axis: the boxes are apart.
fn apart(a: &Shape, b: &Shape, eps: f64) -> bool {
	(0..3).any(|k| a.min[k] > b.max[k] + eps || b.min[k] > a.max[k] + eps)
}

fn shapes_of(objects: &[Value]) -> Vec<Option<Shape>> {
	objects.iter().map(faces_of).collect()
}

/// JS `coplanarDepthRanks(objects)`: id -> rank for every ranked object (rank > 0), in the order a JS Map gives them
/// (an id met twice keeps its first place and its last rank; a record without an id is the key `undefined`, None,
/// apart from an id `null`). `objects` are the authored records in creation order.
pub fn depth_ranks(objects: &[Value]) -> Vec<(Option<Value>, u32)> {
	let mut ranks: Vec<(Option<Value>, u32)> = Vec::new();
	if objects.len() < 2 {
		return ranks;
	}
	let shapes = shapes_of(objects);
	let mut edges: Vec<(usize, usize)> = Vec::new();
	for j in 1..objects.len() {
		let Some(b) = &shapes[j] else { continue };
		for i in 0..j {
			let Some(a) = &shapes[i] else { continue };
			if apart(a, b, DEPTH_GAP) {
				continue;
			}
			let side = winner(a, b);
			if side != 0 {
				edges.push(if side > 0 { (i, j) } else { (j, i) });
			}
		}
	}
	// the longest chains, by relaxation; the cap ends a cycle
	let mut rank = vec![0u32; objects.len()];
	let mut changed = !edges.is_empty();
	while changed {
		changed = false;
		for &(from, to) in &edges {
			let next = MAX_RANK.min(rank[from] + 1);
			if next > rank[to] {
				rank[to] = next;
				changed = true;
			}
		}
	}
	for (index, value) in rank.into_iter().enumerate() {
		if value > 0 {
			let id = objects[index].get("id").cloned();
			match ranks.iter_mut().find(|(k, _)| *k == id) {
				Some(entry) => entry.1 = value,
				None => ranks.push((id, value)),
			}
		}
	}
	ranks
}

/// The rank of the record `id` in `ranks` (`depthRanks.get(object.id) ?? 0`; None: no id, `undefined`).
pub fn rank_of(ranks: &[(Option<Value>, u32)], id: Option<&Value>) -> u32 {
	ranks.iter().find(|(k, _)| k.as_ref() == id).map_or(0, |(_, r)| *r)
}

/// JS `coplanarDepthRanks` over JS values: the Map as its entries, `[[id, rank], ...]`.
pub fn coplanar_depth_ranks(args: &[Value]) -> Value {
	let objects = args.first().and_then(Value::as_arr).unwrap_or(&[]);
	Value::Arr(depth_ranks(objects).into_iter().map(|(id, r)| Value::Arr(vec![id.unwrap_or(Value::Null), Value::Num(r as f64)])).collect())
}

/// One shared plane of a conflict: `{ face, axis, at }` (axis None for tilted faces).
#[derive(Debug, Clone, PartialEq)]
pub struct Plane {
	pub face: String,
	pub axis: Option<&'static str>,
	pub at: f64,
}

/// One pair of objects with same-facing faces in one plane (an id None: the record has none, `undefined`).
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
	pub a: Option<Value>,
	pub b: Option<Value>,
	pub planes: Vec<Plane>,
}

/// JS `round(value)`: `Number(value.toFixed(4))` (the exact decimal of the double, a tie to the larger magnitude;
/// a magnitude of 1e21 or more is the number itself).
fn round4(value: f64) -> f64 {
	if !value.is_finite() || value.abs() >= 1e21 {
		return value;
	}
	let negative = value < 0.0;
	// the exact decimal expansion (a double has at most 1074 fraction digits)
	let text = format!("{:.1100}", value.abs());
	let (int_part, frac) = text.split_once('.').unwrap_or((&text, ""));
	let kept: String = frac.chars().take(4).collect();
	let rest = &frac[4.min(frac.len())..];
	let up = rest.as_bytes().first().is_some_and(|d| *d >= b'5');
	let mut digits: Vec<u8> = format!("{int_part}{kept}").into_bytes();
	if up {
		let mut i = digits.len();
		loop {
			if i == 0 {
				digits.insert(0, b'1');
				break;
			}
			i -= 1;
			if digits[i] == b'9' {
				digits[i] = b'0';
			} else {
				digits[i] += 1;
				break;
			}
		}
	}
	let s = String::from_utf8(digits).unwrap();
	let (i, f) = s.split_at(s.len() - 4);
	let magnitude: f64 = format!("{i}.{f}").parse().unwrap_or(f64::NAN);
	if negative {
		-magnitude
	} else {
		magnitude
	}
}

/// JS `coplanarConflicts(objects)`: for each pair of objects with same-facing faces in one plane, the shared
/// planes ("tops at y=1.05"). Informational for a receipt; it does not decide ranks.
pub fn conflicts(objects: &[Value]) -> Vec<Conflict> {
	const AXES: [&str; 3] = ["x", "y", "z"];
	let mut pairs = Vec::new();
	if objects.len() < 2 {
		return pairs;
	}
	let shapes = shapes_of(objects);
	for j in 1..objects.len() {
		let Some(b) = &shapes[j] else { continue };
		for i in 0..j {
			let Some(a) = &shapes[i] else { continue };
			if apart(a, b, PLANE_EPS) {
				continue;
			}
			let planes: Vec<Plane> = conflicting_faces(a, b)
				.into_iter()
				.map(|face| match (0..3).find(|&k| face.n[k].abs() > NORMAL_DOT) {
					None => Plane { face: "tilted faces".into(), axis: None, at: round4(dot(&face.n, &face.c)) },
					Some(axis) => {
						let sign = if face.n[axis] > 0.0 { "+" } else { "-" };
						let name = match (AXES[axis], sign) {
							("y", "+") => "tops".to_string(),
							("y", "-") => "bottoms".to_string(),
							(x, s) => format!("{s}{x} faces"),
						};
						Plane { face: name, axis: Some(AXES[axis]), at: round4(face.c[axis]) }
					}
				})
				.collect();
			if !planes.is_empty() {
				let id = |o: &Value| o.get("id").cloned();
				pairs.push(Conflict { a: id(&objects[i]), b: id(&objects[j]), planes });
			}
		}
	}
	pairs
}

/// JS `coplanarConflicts` over JS values: `[{ a, b, planes: [{ face, axis, at }] }]`.
pub fn coplanar_conflicts(args: &[Value]) -> Value {
	let objects = args.first().and_then(Value::as_arr).unwrap_or(&[]);
	Value::Arr(
		conflicts(objects)
			.into_iter()
			.map(|c| {
				let planes = c.planes.into_iter().map(|p| Value::obj(vec![("face", Value::str(p.face)), ("axis", p.axis.map_or(Value::Null, Value::str)), ("at", Value::Num(p.at))])).collect();
				// an `undefined` id is left out, as JSON leaves it out
				let fields = [("a", c.a), ("b", c.b)].into_iter().filter_map(|(k, v)| v.map(|v| (k, v)));
				Value::obj(fields.chain([("planes", Value::Arr(planes))]).collect())
			})
			.collect(),
	)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn round4_as_to_fixed() {
		assert_eq!(round4(1.05), 1.05);
		assert_eq!(round4(0.03125), 0.0313);
		assert_eq!(round4(-0.03125), -0.0313);
		assert_eq!(round4(1.00004999), 1.0);
		assert_eq!(round4(9.99996), 10.0);
		assert!(round4(-0.00001).is_sign_negative());
	}

	#[test]
	fn a_later_part_on_the_same_top_is_pulled() {
		let objects = parse(r#"[{"id":"a","renderer":"cube","x":0,"y":0,"z":0,"scaleY":1.05},{"id":"b","renderer":"cube","x":0.2,"y":0.05,"z":0,"scaleX":0.5,"scaleZ":0.5}]"#).unwrap();
		let objects = objects.as_arr().unwrap();
		assert_eq!(depth_ranks(objects), vec![(Some(Value::str("b")), 1)]);
		let c = conflicts(objects);
		assert_eq!(c.len(), 1);
		assert_eq!(c[0].planes, vec![Plane { face: "tops".into(), axis: Some("y"), at: 1.05 }]);
	}

	/// A record without an id and one with the id null are two keys of the JS Map (undefined, null).
	#[test]
	fn no_id_is_not_null() {
		let objects = parse(r#"[{"id":"a","renderer":"plane","x":0,"y":0,"z":0},{"id":null,"renderer":"plane","x":0.1,"y":0,"z":0},{"renderer":"plane","x":0.2,"y":0,"z":0}]"#).unwrap();
		let objects = objects.as_arr().unwrap();
		let ranks = depth_ranks(objects);
		assert_eq!(ranks, vec![(Some(Value::Null), 1), (None, 2)]);
		assert_eq!(rank_of(&ranks, None), 2);
		assert_eq!(rank_of(&ranks, Some(&Value::Null)), 1);
		assert_eq!(coplanar_conflicts(std::slice::from_ref(&Value::Arr(objects.to_vec()))).as_arr().unwrap()[1].get("b"), None);
	}

	/// Bound into the scene's draw (SetProps): the later cube on the same top draws with the polygon offset of its
	/// rank (depthRankProps), the earlier one without; the fill lights aim at themselves under the default toon look.
	#[test]
	fn the_draw_carries_the_rank() {
		let doc = parse(r#"{"scene":{"stage":{"characters":[]},"objects":[{"id":"a","renderer":"cube","x":0,"y":0,"z":0,"rot":0,"scaleY":1.05},{"id":"b","renderer":"cube","x":0.2,"y":0.05,"z":0,"rot":0,"scaleX":0.5,"scaleZ":0.5}]}}"#).unwrap();
		let graph = crate::scene::build::graph_at(&doc, 0, &crate::scene::EditorShow::default());
		let mut offsets = Vec::new();
		for (i, node) in graph.nodes.iter().enumerate() {
			if let crate::scene::three_object::Draws::Item { materials, .. } = &node.draws {
				let mut at = Some(i);
				let mut owner = None;
				while let (Some(j), None) = (at, &owner) {
					owner = graph.nodes[j].user.iter().find(|(k, _)| k == "sceneObjectId").map(|(_, v)| v.clone());
					at = graph.nodes[j].parent;
				}
				if let Some(owner) = owner {
					offsets.push((owner, materials[0].param("polygonOffsetFactor").cloned()));
				}
			}
		}
		assert_eq!(offsets, vec![(Value::str("a"), None), (Value::str("b"), Some(Value::Num(-1.0)))]);
	}

	/// The corpus measure: every recorded or generated case of `CC_COPLANAR` (a JSON array of `{ objects, ranks,
	/// conflicts }` written by the JS, tools in the lane's notes) against this port. Prints the counts.
	#[test]
	fn measure_coplanar() {
		let Ok(path) = std::env::var("CC_COPLANAR") else { return };
		let cases = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let (mut ranks_same, mut conflicts_same, mut n) = (0, 0, 0);
		let mut first: Vec<String> = Vec::new();
		let t0 = std::time::Instant::now();
		for case in cases.as_arr().unwrap() {
			let objects = std::slice::from_ref(case.get("objects").unwrap());
			std::hint::black_box((coplanar_depth_ranks(objects), coplanar_conflicts(objects)));
		}
		let ms = t0.elapsed().as_secs_f64() * 1e3;
		for (i, case) in cases.as_arr().unwrap().iter().enumerate() {
			n += 1;
			let objects = case.get("objects").unwrap();
			let ranks = coplanar_depth_ranks(std::slice::from_ref(objects));
			if ranks == *case.get("ranks").unwrap() {
				ranks_same += 1;
			} else if first.len() < 5 {
				first.push(format!("ranks {i}: {} vs {}", ranks.to_json(), case.get("ranks").unwrap().to_json()));
			}
			let c = coplanar_conflicts(std::slice::from_ref(objects));
			if c == *case.get("conflicts").unwrap() {
				conflicts_same += 1;
			} else if first.len() < 10 {
				first.push(format!("conflicts {i}: {} vs {}", c.to_json(), case.get("conflicts").unwrap().to_json()));
			}
		}
		println!("{{\"cases\":{n},\"ranksSame\":{ranks_same},\"conflictsSame\":{conflicts_same},\"ms\":{ms:.2}}}");
		for f in first {
			println!("{f}");
		}
	}
}
