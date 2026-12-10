//! The stage half of Annotate on the kernel view: what a pen drawing on the viewport points at, read as a mark, and
//! the marks drawn on the stage. Port of the JS the three.js stage had (deleted with it; read at 216f1cc7^ and
//! ef6f19b7^): `src/annotate-hits.js` (191 lines: a screen point's hit, the lasso, the loop lifted into the scene, a
//! finished drawing read as a loop or a stroke), `src/annotate-drawing.js` (99 lines: the drawing laid on its surface
//! and measured there), `src/floor-raycast.js` `floorPointAt` (the y = 0 floor under a point), `nearestPoseBone` of
//! `src/context-chip-actions.js` (the POSE_BONES joint nearest a point on the body), and the marks
//! `src/context-chip-tools.jsx` drew (lines, dots and number badges, editor furniture). The page's glue is
//! `src/kernel/annotate-pen.js`: it takes the canvas's pointer while the pen is armed and hands the read drawing to
//! `createMark` (context-chip-actions.js).
//!
//! Methods (params besides `view`; answers):
//! - `annotate.hit`  { x, y } window pixels: `{ point, hit, normal, ray }` or null (annotate-hits.js `hitAt`), with
//!   `floor`, the floor point under it or null (`floorAt`)
//! - `annotate.read` { screen, hits, floor }: the pen mark's fields (annotate-hits.js `readPen`)
//! - `annotate.bone` { x, y, characterId }: the POSE_BONES id of that character's body under the point, or null
//!   (context-chip-tools.jsx's note click: the rig under the ray, then `nearestPoseBone`)
//! - `annotate.marks` { marks: [{ n, points, anchor }], live: [points] | null, highlighted }: what the stage draws (null)
//! - `annotate.screen` { point }: a mark made off the stage placed in the picture, `{ x, y }` in 0..1 of the view
//!   (context-chip-tools.jsx: `project(camera)` of its anchor, clamped and rounded to 0.001)
//!
//! Changed (listed in the lane's handoff): the scene the rays meet is the kernel view's draw at the playhead (its
//! layer 0 meshes, a mesh's own geometry as drawn), the bodies are the session's posed rigs; the marks are the
//! renderer's 2D overlays (a line 3 px wide, 5 hovered; a one-point mark a dot of 14 px, 20 hovered, where the JS drew
//! a sphere of 0.05 m, 0.07 hovered; the number badge a disc of 16 px with the number in the bundled typeface, drawn
//! into the picture, where the JS laid a DOM pill `.annotate-badge` over the canvas), drawn in the editor view only,
//! as the gizmo layer was.
use cc_doc::json::Value;
use cc_gpu::frame::{self as f, Overlay, Space};
use cc_view::handles::object_gizmo::to_ndc;
use cc_view::handles::three::{add, apply_m4, cross, distance, dot, length_sq, normalize, scale, sub, transform_direction, Eye, Plane, Ray, M4, V3};
use cc_view::page::session::{view_draw, Studio};
use cc_view::scene::rig_model::{normalize_bone_name, POSE_BONES};
use cc_view::scene::stage_characters::{character_views, posed_rig, PosedRig};
use cc_view::scene::SceneDraw;
use std::cell::RefCell;

pub const METHODS: [&str; 5] = ["annotate.hit", "annotate.read", "annotate.bone", "annotate.marks", "annotate.screen"];

/// annotate-hits.js: a stroke whose ends meet within 10% of its size is a loop; the screen polygon's most points.
const CLOSE_FRACTION: f64 = 0.1;
const SCREEN_MAX: usize = 64;
/// annotate-drawing.js: outline points a drawing carries; a face this close to vertical is measured in x and z; a
/// view ray this close to parallel with the surface keeps its own hit point.
const OUTLINE_MAX: usize = 32;
const FLAT: f64 = 0.7;
const GRAZING: f64 = 0.05;
/// The posed body's capsules (annotate-hits.js `CAPSULE_RADIUS`, `CAPSULE_DEFAULT`, `HEAD_CAP_M`).
const CAPSULE_RADIUS: [(&str, f64); 10] = [("head", 0.12), ("neck", 0.06), ("lHand", 0.06), ("rHand", 0.06), ("lFoot", 0.07), ("rFoot", 0.07), ("hips", 0.14), ("spine", 0.13), ("chest", 0.14), ("upperChest", 0.14)];
const CAPSULE_DEFAULT: f64 = 0.07;
const HEAD_CAP_M: f64 = 0.2;
/// context-chip-tools.jsx: marks ride just above what they lie on; their colours.
const LIFT: f64 = 0.015;
const COLOUR: &str = "#f2a33a";
const HOT: &str = "#ff5a1f";
/// The badges' ink (annotate.css `.annotate-badge`).
const INK: &str = "#1c1a17";

fn num(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn xyz(v: &Value) -> V3 {
	[num(v.get("x")), num(v.get("y")), num(v.get("z"))]
}
fn xyz_value(p: V3) -> Value {
	Value::obj(vec![("x", Value::Num(p[0])), ("y", Value::Num(p[1])), ("z", Value::Num(p[2]))])
}
fn xy(v: &Value) -> [f64; 2] {
	[num(v.get("x")), num(v.get("y"))]
}
/// `Math.round(value * 100) / 100`.
fn round(v: f64) -> f64 {
	cc_doc::math::round(v * 100.0) / 100.0
}
fn round_point(p: V3) -> Value {
	xyz_value([round(p[0]), round(p[1]), round(p[2])])
}

// ---------------------------------------------------------------- the camera and the scene the rays meet

/// What a ray is cast through: the camera the viewport shows, the main pane, the draw at the playhead, the posed cast.
struct Stage {
	eye: Eye,
	pane: [f64; 4],
	draw: SceneDraw,
	/// (character id, posed rig) of every shown rig character.
	rigs: Vec<(String, PosedRig)>,
	/// The document's objects (for an object's descendants).
	objects: Vec<Value>,
	characters: Vec<Value>,
}

fn stage_of(s: &Studio) -> Stage {
	let cam = if s.look_through_shot { s.shot_camera() } else { s.eye.cam.clone() };
	let stage = s.doc.get("scene").and_then(|x| x.get("stage")).cloned().unwrap_or(Value::Null);
	let cast = cc_view::scene::figure::opened_cast(&stage);
	let views = character_views(&cast, s.frame as f64);
	let rigs = views
		.iter()
		.filter(|v| v.model != "proxy-figure" && cc_view::scene::rig_model::rig_data(&v.model).is_some())
		.filter_map(|v| posed_rig(v, s.frame as f64, &cc_view::scene::three_object::IDENTITY).map(|p| (v.pick_id.clone(), p)))
		.collect();
	let objects = s.doc.path(&["scene", "objects"]).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	Stage { eye: Eye::of(&cam), pane: s.setup.main_pane, draw: view_draw(s), rigs, objects, characters: cast }
}

impl Stage {
	/// annotate-hits.js `ndc(x, y)`: the window pixel in the main pane's device coordinates (not clamped).
	fn ndc(&self, x: f64, y: f64) -> [f64; 2] {
		let r = self.pane;
		[((x - r[0]) / r[2]) * 2.0 - 1.0, -((y - r[1]) / r[3]) * 2.0 + 1.0]
	}
	fn ray(&self, x: f64, y: f64) -> Ray {
		self.eye.ray(self.ndc(x, y))
	}
	/// `toScreen(v)`: window pixels and the NDC depth.
	fn to_screen(&self, v: V3) -> V3 {
		let p = self.eye.project(v);
		[self.pane[0] + ((p[0] + 1.0) / 2.0) * self.pane[2], self.pane[1] + ((1.0 - p[1]) / 2.0) * self.pane[3], p[2]]
	}
	/// floor-raycast.js `floorPointAt`: where the ray meets the y = 0 floor.
	fn floor_at(&self, x: f64, y: f64) -> Option<V3> {
		to_ndc(&self.pane, x, y)?;
		let hit = self.ray(x, y).intersect_plane(&Plane { normal: [0.0, 1.0, 0.0], constant: 0.0 })?;
		Some([hit[0], 0.0, hit[2]])
	}
	/// annotate-hits.js `normalized(screen)`: the polygon in 0..1 of the view, at most 64 points.
	fn normalized(&self, screen: &[[f64; 2]]) -> Value {
		let r = self.pane;
		let step = 1.max(screen.len().div_ceil(SCREEN_MAX));
		let k = |v: f64| cc_doc::math::round(v.clamp(0.0, 1.0) * 1000.0) / 1000.0;
		Value::Arr(screen.iter().step_by(step).map(|p| Value::obj(vec![("x", Value::Num(k((p[0] - r[0]) / r[2]))), ("y", Value::Num(k((p[1] - r[1]) / r[3])))])).collect())
	}
	fn rig(&self, id: &str) -> Option<&PosedRig> {
		self.rigs.iter().find(|(c, _)| c == id).map(|(_, r)| r)
	}
}

/// One mesh hit of the draw: distance, world point, the triangle's world normal, the item.
struct MeshHit {
	distance: f64,
	point: V3,
	normal: V3,
	item: usize,
}

fn material_side(m: &f::Material) -> f::Side {
	match m {
		f::Material::Standard { base, .. }
		| f::Material::Physical { base, .. }
		| f::Material::Basic { base, .. }
		| f::Material::Normal { base, .. }
		| f::Material::Matcap { base, .. }
		| f::Material::Line { base, .. }
		| f::Material::Sprite { base, .. }
		| f::Material::Program { base, .. } => base.side,
	}
}

/// `raycaster.intersectObjects(scene.children, true)` with the raycaster on layer 0, the meshes that are shown: every
/// triangle hit (Mesh.raycast through matrixWorld; the face's normal through `transformDirection`), nearest first.
fn mesh_hits(ray: &Ray, draw: &SceneDraw) -> Vec<MeshHit> {
	let mut out = Vec::new();
	for (i, info) in draw.info.iter().enumerate() {
		let item = &draw.list.items[i];
		if info.layers & 1 == 0 || !matches!(info.kind.as_str(), "Mesh" | "SkinnedMesh" | "InstancedMesh") || !item.visible {
			continue;
		}
		let Some(mesh) = draw.list.meshes.get(item.mesh.0 as usize) else { continue };
		if !matches!(mesh.topology, None | Some(f::Topology::Triangles)) {
			continue;
		}
		let side = item.materials.first().and_then(|m| draw.list.materials.get(m.0 as usize)).map_or(f::Side::Front, material_side);
		let world = info.world;
		let local = ray.apply_m4(&cc_view::handles::three::invert(&world));
		let p = |k: u32| -> V3 { let v = mesh.positions[k as usize]; [v[0] as f64, v[1] as f64, v[2] as f64] };
		let count = if mesh.indices.is_empty() { mesh.positions.len() as u32 } else { mesh.indices.len() as u32 };
		let index = |k: u32| if mesh.indices.is_empty() { k } else { mesh.indices[k as usize] };
		let mut t = 0;
		while t + 2 < count {
			let (a, b, c) = (p(index(t)), p(index(t + 1)), p(index(t + 2)));
			t += 3;
			let hit = match side {
				f::Side::Back => local.intersect_triangle(c, b, a, true),
				f::Side::Double => local.intersect_triangle(a, b, c, false),
				_ => local.intersect_triangle(a, b, c, true),
			};
			let Some(point) = hit else { continue };
			let world_point = apply_m4(point, &world);
			// Triangle.getNormal(a, b, c), then transformDirection(matrixWorld)
			let n = cross(sub(c, b), sub(a, b));
			let n = if length_sq(n) > 0.0 { normalize(n) } else { [0.0, 0.0, 0.0] };
			out.push(MeshHit { distance: distance(ray.origin, world_point), point: world_point, normal: transform_direction(n, &world), item: i });
		}
	}
	out.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal));
	out
}

/// annotate-hits.js `faceOf`: the hit face's world normal named.
fn face_of(n: V3) -> &'static str {
	if n[1] > 0.7 {
		"top"
	} else if n[1] < -0.7 {
		"bottom"
	} else if n[0].abs() > n[2].abs() {
		if n[0] > 0.0 {
			"right"
		} else {
			"left"
		}
	} else if n[2] > 0.0 {
		"front"
	} else {
		"back"
	}
}

// ---------------------------------------------------------------- the posed body

/// `/(Left|Right)Hand(Thumb|Index|Middle|Ring|Pinky)(\d)$/` on a bone name: (side, finger, digit).
fn finger(name: &str) -> Option<(String, String, char)> {
	let digit = name.chars().last().filter(char::is_ascii_digit)?;
	let rest = &name[..name.len() - 1];
	for f in ["Thumb", "Index", "Middle", "Ring", "Pinky"] {
		if let Some(head) = rest.strip_suffix(f) {
			for side in ["Left", "Right"] {
				if head.ends_with(&format!("{side}Hand")) {
					return Some((side.to_string(), f.to_string(), digit));
				}
			}
		}
	}
	None
}

/// The POSE_BONES row a bone name matches: `name === target || name.endsWith(target)` on normalised names.
fn pose_entry(bone_name: &str) -> Option<&'static str> {
	let name = normalize_bone_name(bone_name);
	POSE_BONES.iter().find(|(_, bone)| {
		let target = normalize_bone_name(bone);
		name == target || name.ends_with(&target)
	}).map(|(id, _)| *id)
}

fn position(m: &M4) -> V3 {
	[m[12], m[13], m[14]]
}

/// three.js `Ray.distanceSqToSegment(v0, v1, pointOnRay, pointOnSegment)`.
fn distance_sq_to_segment(ray: &Ray, v0: V3, v1: V3) -> (f64, V3, V3) {
	let seg_center = scale(add(v0, v1), 0.5);
	let seg_dir = normalize(sub(v1, v0));
	let diff = sub(ray.origin, seg_center);
	let seg_extent = distance(v0, v1) * 0.5;
	let a01 = -dot(ray.direction, seg_dir);
	let b0 = dot(diff, ray.direction);
	let b1 = -dot(diff, seg_dir);
	let c = length_sq(diff);
	let det = (1.0 - a01 * a01).abs();
	let (s0, s1, sqr);
	if det > 0.0 {
		let mut a = a01 * b1 - b0;
		let mut b = a01 * b0 - b1;
		let ext_det = seg_extent * det;
		if a >= 0.0 {
			if b >= -ext_det {
				if b <= ext_det {
					let inv = 1.0 / det;
					a *= inv;
					b *= inv;
					sqr = a * (a + a01 * b + 2.0 * b0) + b * (a01 * a + b + 2.0 * b1) + c;
				} else {
					b = seg_extent;
					a = (-(a01 * b + b0)).max(0.0);
					sqr = -a * a + b * (b + 2.0 * b1) + c;
				}
			} else {
				b = -seg_extent;
				a = (-(a01 * b + b0)).max(0.0);
				sqr = -a * a + b * (b + 2.0 * b1) + c;
			}
		} else if b <= -ext_det {
			a = (-(-a01 * seg_extent + b0)).max(0.0);
			b = if a > 0.0 { -seg_extent } else { (-b1).max(-seg_extent).min(seg_extent) };
			sqr = -a * a + b * (b + 2.0 * b1) + c;
		} else if b <= ext_det {
			a = 0.0;
			b = (-b1).max(-seg_extent).min(seg_extent);
			sqr = b * (b + 2.0 * b1) + c;
		} else {
			a = (-(a01 * seg_extent + b0)).max(0.0);
			b = if a > 0.0 { seg_extent } else { (-b1).max(-seg_extent).min(seg_extent) };
			sqr = -a * a + b * (b + 2.0 * b1) + c;
		}
		s0 = a;
		s1 = b;
	} else {
		let b = if a01 > 0.0 { -seg_extent } else { seg_extent };
		let a = (-(a01 * b + b0)).max(0.0);
		sqr = -a * a + b * (b + 2.0 * b1) + c;
		s0 = a;
		s1 = b;
	}
	(sqr, ray.at(s0), add(seg_center, scale(seg_dir, s1)))
}

/// The first child bone of `i` that is not a finger (`bone.children.find(...)`), when `skip_fingers`; else the first.
fn child_bone(rig: &PosedRig, i: usize, skip_fingers: bool) -> Option<usize> {
	rig.rig.data.children[i].iter().copied().find(|&c| !skip_fingers || finger(&rig.rig.bone_names[c]).is_none())
}

/// annotate-hits.js `capsuleHit(ray, rig)`: a capsule round each named bone (joint to its child joint), the nearest
/// one the ray passes within its radius: (distance along the ray, POSE_BONES id, the point on the bone).
fn capsule_hit(ray: &Ray, rig: &PosedRig) -> Option<(f64, &'static str, V3)> {
	let mut best: Option<(f64, &'static str, V3)> = None;
	for &i in &rig.rig.order {
		let name = &rig.rig.bone_names[i];
		if finger(name).is_some() {
			continue;
		}
		let Some(id) = pose_entry(name) else { continue };
		let a = position(&rig.worlds[i]);
		let b = match child_bone(rig, i, true) {
			Some(c) => position(&rig.worlds[c]),
			None => add(a, [0.0, if id == "head" { HEAD_CAP_M } else { 0.05 }, 0.0]),
		};
		let radius = CAPSULE_RADIUS.iter().find(|(k, _)| *k == id).map_or(CAPSULE_DEFAULT, |(_, r)| *r);
		let (sq, on_ray, on_bone) = distance_sq_to_segment(ray, a, b);
		if sq > radius * radius {
			continue;
		}
		let d = distance(on_ray, ray.origin);
		if best.as_ref().is_none_or(|(bd, _, _)| d < *bd) {
			best = Some((d, id, on_bone));
		}
	}
	best
}

/// context-chip-actions.js `nearestPoseBone(rig, point)`: the POSE_BONES joint nearest a world point on the body
/// (distance to each matched bone's segment, bone to its first child bone, clamped).
pub fn nearest_pose_bone(rig: &PosedRig, point: V3) -> Option<&'static str> {
	let mut best: Option<(&'static str, f64)> = None;
	for &i in &rig.rig.order {
		let Some(id) = pose_entry(&rig.rig.bone_names[i]) else { continue };
		let a = position(&rig.worlds[i]);
		let b = child_bone(rig, i, false).map_or(a, |c| position(&rig.worlds[c]));
		// Line3.closestPointToPoint(point, true)
		let d = sub(b, a);
		let span = dot(d, d);
		let t = if span == 0.0 { 0.0 } else { (dot(d, sub(point, a)) / span).clamp(0.0, 1.0) };
		let dist = distance(add(scale(d, t), a), point);
		if best.is_none_or(|(_, bd)| dist < bd) {
			best = Some((id, dist));
		}
	}
	best.map(|(id, _)| id)
}

/// annotate-hits.js `joints(rig)`: the named joints in traverse order (POSE_BONES ids, the finger joints as IK track
/// names such as `leftIndex2`), each once: (id, a POSE_BONES joint, the joint's world place).
fn joints(rig: &PosedRig) -> Vec<(String, bool, V3)> {
	let mut found: Vec<(String, bool, V3)> = Vec::new();
	for &i in &rig.rig.order {
		let name = &rig.rig.bone_names[i];
		let fing = finger(name);
		let entry = if fing.is_some() { None } else { pose_entry(name) };
		let id = match (&fing, entry) {
			(Some((side, f, d)), _) => Some(format!("{}{f}{d}", side.to_lowercase())),
			(None, Some(id)) => Some(id.to_string()),
			_ => None,
		};
		if let Some(id) = id {
			if !found.iter().any(|(k, _, _)| *k == id) {
				found.push((id, entry.is_some(), position(&rig.worlds[i])));
			}
		}
	}
	found
}

// ---------------------------------------------------------------- annotate-hits.js

/// What lies under a point: (point, hit, normal or None on a body). The nearest mesh along the ray, a posed body part
/// nearer than it, or the floor.
fn point_at(st: &Stage, x: f64, y: f64) -> Option<(V3, Value, Option<V3>)> {
	let ray = st.ray(x, y);
	let first = mesh_hits(&ray, &st.draw).into_iter().next();
	let mut body: Option<(f64, &'static str, V3, &str)> = None;
	for (id, rig) in &st.rigs {
		if let Some((d, bone, p)) = capsule_hit(&ray, rig) {
			if body.as_ref().is_none_or(|b| d < b.0) {
				body = Some((d, bone, p, id));
			}
		}
	}
	if let Some((d, bone, p, id)) = body {
		if first.as_ref().is_none_or(|h| d < h.distance) {
			return Some((p, Value::obj(vec![("type", Value::str("character")), ("id", Value::str(id)), ("bone", Value::str(bone))]), None));
		}
	}
	if let Some(h) = first {
		let owner = &st.draw.info[h.item].owner;
		if let Some(id) = owner.get("sceneObjectId").and_then(Value::as_str) {
			return Some((h.point, Value::obj(vec![("type", Value::str("object")), ("id", Value::str(id)), ("face", Value::str(face_of(h.normal)))]), Some(h.normal)));
		}
		if let Some(id) = owner.get("characterPick").and_then(Value::as_str) {
			let bone = st.rig(id).and_then(|r| nearest_pose_bone(r, h.point)).map_or(Value::Null, Value::str);
			return Some((h.point, Value::obj(vec![("type", Value::str("character")), ("id", Value::str(id)), ("bone", bone)]), None));
		}
		if h.point[1] > 0.03 {
			let name = &st.draw.info[h.item].name;
			let name = if name.is_empty() { Value::Null } else { Value::str(name.clone()) };
			return Some((h.point, Value::obj(vec![("type", Value::str("environment")), ("id", name.clone()), ("name", name)]), Some(h.normal)));
		}
	}
	let floor = st.floor_at(x, y)?;
	Some((floor, Value::obj(vec![("type", Value::str("floor")), ("id", Value::Null)]), Some([0.0, 1.0, 0.0])))
}

/// `hitAt(x, y)`: `{ point, hit, normal, ray }` or null.
fn hit_at(st: &Stage, x: f64, y: f64) -> Value {
	let Some((point, hit, normal)) = point_at(st, x, y) else { return Value::Null };
	let ray = st.ray(x, y);
	Value::obj(vec![
		("floor", st.floor_at(x, y).map_or(Value::Null, xyz_value)),
		("point", xyz_value(point)),
		("hit", hit),
		("normal", normal.map_or(Value::Null, xyz_value)),
		("ray", Value::obj(vec![("origin", xyz_value(ray.origin)), ("direction", xyz_value(ray.direction))])),
	])
}

fn in_polygon(p: [f64; 2], poly: &[[f64; 2]]) -> bool {
	let mut inside = false;
	let mut j = poly.len().wrapping_sub(1);
	for i in 0..poly.len() {
		let (a, b) = (poly[i], poly[j]);
		if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0] {
			inside = !inside;
		}
		j = i;
	}
	inside
}

fn crosses(p: [f64; 2], q: [f64; 2], r: [f64; 2], s: [f64; 2]) -> bool {
	let d = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
	d(p, q, r) * d(p, q, s) < 0.0 && d(r, s, p) * d(r, s, q) < 0.0
}

/// `closed(screen)`: a loop: its ends meet (within 10% of its size), or it crosses itself.
fn closed(screen: &[[f64; 2]]) -> bool {
	if screen.len() < 6 {
		return false;
	}
	let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
	for p in screen {
		x0 = x0.min(p[0]);
		x1 = x1.max(p[0]);
		y0 = y0.min(p[1]);
		y1 = y1.max(p[1]);
	}
	let size = (x1 - x0).hypot(y1 - y0);
	let last = screen[screen.len() - 1];
	if size > 8.0 && (screen[0][0] - last[0]).hypot(screen[0][1] - last[1]) <= CLOSE_FRACTION * size {
		return true;
	}
	for i in 0..screen.len() - 1 {
		for j in i + 2..screen.len() - 1 {
			if crosses(screen[i], screen[i + 1], screen[j], screen[j + 1]) {
				return true;
			}
		}
	}
	false
}

/// `tally(list)`: the most frequent value (the first seen among equals: a Map keeps insertion order, the sort is stable).
fn tally(list: &[String]) -> Option<String> {
	let mut counts: Vec<(String, usize)> = Vec::new();
	for k in list {
		match counts.iter_mut().find(|(c, _)| c == k) {
			Some(e) => e.1 += 1,
			None => counts.push((k.clone(), 1)),
		}
	}
	counts.sort_by(|a, b| b.1.cmp(&a.1));
	counts.into_iter().next().map(|(k, _)| k)
}

/// `ordered(list)`: the values that are set, each once, in order.
fn ordered(list: &[Value]) -> Value {
	let mut out: Vec<Value> = Vec::new();
	for v in list {
		let set = !(v.is_null() || v.as_str() == Some(""));
		if set && !out.contains(v) {
			out.push(v.clone());
		}
	}
	Value::Arr(out)
}

/// The box of the drawn meshes `keep(owner)` picks (Box3.setFromObject over a group: each mesh's geometry box through
/// its matrixWorld), or None when empty.
fn bounds(draw: &SceneDraw, keep: impl Fn(&Value) -> bool) -> Option<(V3, V3)> {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for (i, info) in draw.info.iter().enumerate() {
		let item = &draw.list.items[i];
		if !item.visible || !keep(&info.owner) {
			continue;
		}
		let Some(mesh) = draw.list.meshes.get(item.mesh.0 as usize) else { continue };
		if mesh.positions.is_empty() {
			continue;
		}
		let (mut a, mut b) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		for p in &mesh.positions {
			for k in 0..3 {
				a[k] = a[k].min(p[k] as f64);
				b[k] = b[k].max(p[k] as f64);
			}
		}
		// Box3.applyMatrix4: the eight corners
		for c in 0..8 {
			let corner = [if c & 1 == 0 { a[0] } else { b[0] }, if c & 2 == 0 { a[1] } else { b[1] }, if c & 4 == 0 { a[2] } else { b[2] }];
			let w = apply_m4(corner, &info.world);
			for k in 0..3 {
				lo[k] = lo[k].min(w[k]);
				hi[k] = hi[k].max(w[k]);
			}
		}
	}
	(lo[0] <= hi[0]).then_some((lo, hi))
}

/// The ids under `root` in the document's parent tree (the root itself first): a record's group holds its children's.
fn subtree(objects: &[Value], root: &str) -> Vec<String> {
	let mut out = vec![root.to_string()];
	let mut i = 0;
	while i < out.len() {
		let at = out[i].clone();
		for o in objects {
			if o.get("parent").and_then(Value::as_str) == Some(at.as_str()) {
				if let Some(id) = o.get("id").and_then(Value::as_str) {
					if !out.iter().any(|k| k == id) {
						out.push(id.to_string());
					}
				}
			}
		}
		i += 1;
	}
	out
}

/// `lasso(poly)`: inside a screen polygon, characters by their middle or any joint (the joints inside, most central
/// first), then objects by their middle: (members, the mean NDC depth of what was enclosed).
fn lasso(st: &Stage, poly: &[[f64; 2]]) -> (Vec<Value>, Option<f64>) {
	let mut members = Vec::new();
	let mut depths = Vec::new();
	let n = poly.len() as f64;
	let (cx, cy) = (poly.iter().map(|p| p[0]).sum::<f64>() / n, poly.iter().map(|p| p[1]).sum::<f64>() / n);
	let middle_inside = |b: Option<(V3, V3)>| -> Option<V3> {
		let (lo, hi) = b?;
		let s = st.to_screen(scale(add(lo, hi), 0.5));
		(s[2] < 1.0 && in_polygon([s[0], s[1]], poly)).then_some(s)
	};
	for character in &st.characters {
		let Some(id) = character.get("id").and_then(Value::as_str) else { continue };
		let Some(rig) = st.rig(id) else { continue };
		let mut inside: Vec<(String, bool, V3)> =
			joints(rig).into_iter().map(|(k, pose, at)| (k, pose, st.to_screen(at))).filter(|(_, _, s)| s[2] < 1.0 && in_polygon([s[0], s[1]], poly)).collect();
		inside.sort_by(|a, b| (a.2[0] - cx).hypot(a.2[1] - cy).partial_cmp(&(b.2[0] - cx).hypot(b.2[1] - cy)).unwrap_or(std::cmp::Ordering::Equal));
		let middle = middle_inside(bounds(&st.draw, |o| o.get("characterPick").and_then(Value::as_str) == Some(id)));
		if inside.is_empty() && middle.is_none() {
			continue;
		}
		let bones: Vec<Value> = inside.iter().map(|(k, _, _)| Value::str(k.clone())).collect();
		let bone = inside.iter().find(|(_, pose, _)| *pose).map(|(k, _, _)| Value::str(k.clone())).or_else(|| bones.first().cloned()).unwrap_or(Value::Null);
		members.push(Value::obj(vec![("type", Value::str("character")), ("id", Value::str(id)), ("bone", bone), ("bones", Value::Arr(bones))]));
		if inside.is_empty() {
			depths.push(middle.map_or(0.0, |m| m[2]));
		} else {
			depths.extend(inside.iter().map(|(_, _, s)| s[2]));
		}
	}
	// scene.traverse: each record's group, parents before their children, in the document's order
	let mut seen: Vec<String> = Vec::new();
	for info in &st.draw.info {
		let Some(id) = info.owner.get("sceneObjectId").and_then(Value::as_str) else { continue };
		if seen.iter().any(|k| k == id) {
			continue;
		}
		seen.push(id.to_string());
		if members.iter().any(|m| m.get("id").and_then(Value::as_str) == Some(id)) {
			continue;
		}
		let under = subtree(&st.objects, id);
		if let Some(m) = middle_inside(bounds(&st.draw, |o| o.get("sceneObjectId").and_then(Value::as_str).is_some_and(|k| under.iter().any(|u| u == k)))) {
			members.push(Value::obj(vec![("type", Value::str("object")), ("id", Value::str(id))]));
			depths.push(m[2]);
		}
	}
	let depth = (!depths.is_empty()).then(|| depths.iter().sum::<f64>() / depths.len() as f64);
	(members, depth)
}

/// `liftLoop(screen, depth)`: the screen loop lifted into the scene at `depth`, or laid on the floor without one.
fn lift_loop(st: &Stage, screen: &[[f64; 2]], depth: Option<f64>) -> Vec<V3> {
	match depth {
		None => screen.iter().filter_map(|p| st.floor_at(p[0], p[1])).collect(),
		Some(d) => screen.iter().map(|p| { let v = st.ndc(p[0], p[1]); st.eye.unproject([v[0], v[1], d]) }).collect(),
	}
}

/// One sample of a drawing: what `hitAt` answered.
struct Sample {
	point: V3,
	hit: Value,
	normal: Option<V3>,
	ray: Option<(V3, V3)>,
}

fn sample_of(v: &Value) -> Sample {
	let ray = v.get("ray").filter(|r| !r.is_null()).map(|r| (xyz(r.get("origin").unwrap_or(&Value::Null)), xyz(r.get("direction").unwrap_or(&Value::Null))));
	Sample { point: xyz(v.get("point").unwrap_or(&Value::Null)), hit: v.get("hit").cloned().unwrap_or(Value::Null), normal: v.get("normal").filter(|n| !n.is_null()).map(xyz), ray }
}

fn text_of(v: Option<&Value>) -> String {
	match v {
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Null) | None => "null".into(),
		Some(other) => other.to_json(),
	}
}

/// `${hit.type}:${hit.id}`.
fn hit_key(hit: &Value) -> String {
	format!("{}:{}", text_of(hit.get("type")), if hit.get("id").is_none() { "undefined".into() } else { text_of(hit.get("id")) })
}

/// `readPen({ screen, hits, floor })`: a finished pen drawing read as a loop or a stroke.
fn read_pen(st: &Stage, screen: &[[f64; 2]], samples: &[Sample], floor: &Value) -> Value {
	if closed(screen) {
		let (members, depth) = lasso(st, screen);
		let main = members.iter().find(|m| m.get("type").and_then(Value::as_str) == Some("character") && m.get("bones").and_then(Value::as_arr).is_some_and(|b| !b.is_empty())).or(members.first()).cloned();
		let mut ring = screen.to_vec();
		ring.push(screen[0]);
		return Value::obj(vec![
			("shape", Value::str("loop")),
			("hit", main.unwrap_or_else(|| Value::obj(vec![("type", Value::str("floor")), ("id", Value::Null)]))),
			("members", Value::Arr(members)),
			("points", Value::Arr(lift_loop(st, &ring, depth).into_iter().map(xyz_value).collect())),
			("screen", st.normalized(screen)),
			("drawing", read_drawing(samples, true)),
		]);
	}
	let keys: Vec<String> = samples.iter().map(|s| hit_key(&s.hit)).collect();
	let key = tally(&keys).unwrap_or_default();
	let on: Vec<&Sample> = samples.iter().filter(|s| hit_key(&s.hit) == key).collect();
	let first = on.first().map_or_else(|| samples[0].hit.clone(), |s| s.hit.clone());
	let points = Value::Arr(samples.iter().map(|s| xyz_value(s.point)).collect());
	let drawing = read_drawing(samples, false);
	let field = |k: &str| -> Vec<Value> { on.iter().map(|s| s.hit.get(k).cloned().unwrap_or(Value::Null)).collect() };
	let tallied = |k: &str| -> Value { tally(&field(k).iter().map(|v| text_of(Some(v))).collect::<Vec<_>>()).map_or(Value::Null, |t| field(k).into_iter().find(|v| text_of(Some(v)) == t).unwrap_or(Value::Null)) };
	let with = |hit: &Value, extra: Vec<(&str, Value)>| -> Value {
		let mut h = hit.clone();
		for (k, v) in extra {
			h.set(k, v);
		}
		h
	};
	match first.get("type").and_then(Value::as_str) {
		Some("character") => {
			let hit = with(&first, vec![("bone", tallied("bone")), ("bones", ordered(&field("bone")))]);
			Value::obj(vec![("shape", Value::str("stroke")), ("hit", hit), ("points", points), ("screen", st.normalized(screen)), ("drawing", drawing)])
		}
		Some("object") => {
			let hit = with(&first, vec![("face", tallied("face")), ("faces", ordered(&field("face")))]);
			Value::obj(vec![("shape", Value::str("stroke")), ("hit", hit), ("points", points), ("screen", st.normalized(screen)), ("drawing", drawing)])
		}
		_ => {
			let hit = if samples[0].hit.get("type").and_then(Value::as_str) == Some("character") { samples[0].hit.clone() } else { first };
			Value::obj(vec![("shape", Value::str("route")), ("hit", hit), ("points", points), ("floor", floor.clone()), ("screen", st.normalized(screen)), ("drawing", drawing)])
		}
	}
}

// ---------------------------------------------------------------- annotate-drawing.js

/// `${hit.type}:${hit.id}:${hit.face ?? ""}`.
fn surface_key(s: &Sample) -> String {
	let face = s.hit.get("face").filter(|f| !f.is_null()).map_or(String::new(), |f| text_of(Some(f)));
	format!("{}:{face}", hit_key(&s.hit))
}

/// route-sketch.js `simplifyStroke(points, max, epsilon)` on the plane's (x, z): Douglas-Peucker with a growing
/// tolerance until at most `max` remain.
fn simplify_stroke(points: &[[f64; 2]], max: usize, epsilon: f64) -> Vec<[f64; 2]> {
	let seg = |p: [f64; 2], a: [f64; 2], b: [f64; 2]| {
		let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
		let span = dx * dx + dz * dz;
		let t = if span != 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / span).clamp(0.0, 1.0) } else { 0.0 };
		(p[0] - (a[0] + t * dx)).hypot(p[1] - (a[1] + t * dz))
	};
	let simplify = |eps: f64| -> Vec<[f64; 2]> {
		if points.len() < 3 {
			return points.to_vec();
		}
		let mut keep = vec![false; points.len()];
		keep[0] = true;
		keep[points.len() - 1] = true;
		let mut stack = vec![(0usize, points.len() - 1)];
		while let Some((first, last)) = stack.pop() {
			let (mut worst, mut index) = (-1.0, 0usize);
			for i in first + 1..last {
				let d = seg(points[i], points[first], points[last]);
				if d > worst {
					worst = d;
					index = i;
				}
			}
			if worst > eps {
				keep[index] = true;
				stack.push((first, index));
				stack.push((index, last));
			}
		}
		points.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
	};
	let mut eps = epsilon;
	let mut fitted = simplify(eps);
	while fitted.len() > max {
		eps *= 1.5;
		fitted = simplify(eps);
	}
	fitted
}

/// `readDrawing(samples, { closed })`: the stroke laid on the surface most of its samples hit and measured there.
fn read_drawing(samples: &[Sample], is_closed: bool) -> Value {
	if samples.len() < 2 {
		return Value::Null;
	}
	// mainSurface
	let keys: Vec<String> = samples.iter().map(surface_key).collect();
	let key = tally(&keys).unwrap_or_default();
	let on: Vec<&Sample> = samples.iter().filter(|s| surface_key(s) == key).collect();
	// planeOf
	let mut origin = [0.0; 3];
	let mut normal = [0.0; 3];
	for s in &on {
		origin = add(origin, s.point);
		if let Some(n) = s.normal {
			normal = add(normal, n);
		} else if let Some((_, d)) = s.ray {
			normal = sub(normal, d);
		}
	}
	origin = scale(origin, 1.0 / on.len() as f64);
	if length_sq(normal) < 1e-9 {
		normal = [0.0, 1.0, 0.0];
	}
	normal = normalize(normal);
	let hit = &on[0].hit;
	if hit.get("type").and_then(Value::as_str) == Some("floor") {
		origin[1] = 0.0;
		normal = [0.0, 1.0, 0.0];
	}
	// axesOf
	let in_plane = |axis: V3, away: Option<V3>| {
		let mut out = add(axis, scale(normal, -dot(axis, normal)));
		if let Some(a) = away {
			out = add(out, scale(a, -dot(out, a)));
		}
		normalize(out)
	};
	let (names, u, v, upright) = if normal[1].abs() >= FLAT {
		let u = in_plane([1.0, 0.0, 0.0], None);
		(["x", "z"], u, in_plane([0.0, 0.0, 1.0], Some(u)), false)
	} else {
		let u = normalize(cross([0.0, 1.0, 0.0], normal));
		(["across", "up"], u, normalize(cross(normal, u)), true)
	};
	// laid
	let laid = |s: &Sample| -> V3 {
		if let Some((o, d)) = s.ray {
			let direction = normalize(d);
			let facing = dot(direction, normal);
			if facing.abs() > GRAZING {
				let t = dot(sub(origin, o), normal) / facing;
				if t > 0.0 {
					return add(o, scale(direction, t));
				}
			}
		}
		add(s.point, scale(normal, -dot(sub(s.point, origin), normal)))
	};
	let flat: Vec<[f64; 2]> = samples.iter().map(|s| { let p = sub(laid(s), origin); [dot(p, u), dot(p, v)] }).collect();
	let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
	for p in &flat {
		u0 = u0.min(p[0]);
		u1 = u1.max(p[0]);
		v0 = v0.min(p[1]);
		v1 = v1.max(p[1]);
	}
	let world = |p: [f64; 2]| add(add(origin, scale(u, p[0])), scale(v, p[1]));
	let span = (u1 - u0).max(v1 - v0);
	let mut ring = flat.clone();
	if is_closed {
		ring.push(flat[0]);
	}
	let outline: Vec<Value> = simplify_stroke(&ring, OUTLINE_MAX, (span * 0.01).max(0.005)).into_iter().map(|p| round_point(world(p))).collect();
	let n = normal;
	let mut surface = vec![("type", hit.get("type").cloned().unwrap_or(Value::Null)), ("id", hit.get("id").filter(|i| !i.is_null()).cloned().unwrap_or(Value::Null))];
	if let Some(face) = hit.get("face").filter(|f| !(f.is_null() || f.as_str() == Some(""))) {
		surface.push(("face", face.clone()));
	}
	surface.push(("normal", Value::Arr(vec![Value::Num(round(n[0])), Value::Num(round(n[1])), Value::Num(round(n[2]))])));
	let mut out = vec![
		("surface", Value::obj(surface)),
		("closed", Value::Bool(is_closed)),
		("anchor", round_point(world([(u0 + u1) / 2.0, (v0 + v1) / 2.0]))),
		("extent_m", Value::obj(vec![(names[0], Value::Num(round(u1 - u0))), (names[1], Value::Num(round(v1 - v0)))])),
	];
	if is_closed {
		let mut twice = 0.0;
		for i in 0..flat.len() {
			let (a, b) = (flat[i], flat[(i + 1) % flat.len()]);
			twice += a[0] * b[1] - b[0] * a[1];
		}
		out.push(("area_m2", Value::Num(round(twice.abs() / 2.0))));
	}
	if upright {
		let r = |a: V3| Value::Arr(a.iter().map(|x| Value::Num(round(*x))).collect());
		out.push(("axes", Value::obj(vec![("across", r(u)), ("up", r(v))])));
	}
	out.push(("outline", Value::Arr(outline)));
	Value::obj(out)
}

// ---------------------------------------------------------------- the marks on the stage

/// What the stage draws for Annotate: each unsent mark's number and points, the drawing in progress, the hovered mark.
#[derive(Default)]
struct Shown {
	/// (number, points, the anchor of a mark with no point)
	marks: Vec<(i64, Vec<V3>, Option<V3>)>,
	live: Vec<V3>,
	highlighted: Option<i64>,
}

thread_local! {
	static SHOWN: RefCell<Shown> = RefCell::new(Shown::default());
}

/// `#rrggbb` as linear RGBA.
fn colour(hex: &str) -> f::Rgba {
	let c = |i: usize| {
		let s = u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
		if s <= 0.04045 {
			s / 12.92
		} else {
			((s + 0.055) / 1.055).powf(2.4)
		}
	};
	[c(1), c(3), c(5), 1.0]
}

fn lifted(p: V3) -> f::Vec3 {
	[p[0] as f32, (p[1] + LIFT) as f32, p[2] as f32]
}

fn line(points: &[V3], color: f::Rgba, width: f32) -> Overlay {
	let mut pairs = Vec::new();
	for w in points.windows(2) {
		pairs.push(lifted(w[0]));
		pairs.push(lifted(w[1]));
	}
	Overlay::Lines { space: Space::World, points: pairs, color, width_px: width, depth_test: false, pick: f::PickId(0) }
}

/// The marks as the renderer's overlays (context-chip-tools.jsx's group and badges), in the editor view only. `frame`:
/// where the page's window lies in the drawn target (paint.rs `framed`).
pub fn overlays(s: &Studio, list: &mut f::DrawList, frame: &crate::paint::Frame) {
	if s.look_through_shot {
		return;
	}
	let eye = Eye::of(&s.eye.cam);
	let dpr = s.setup.dpr.max(1e-3);
	SHOWN.with(|shown| {
		let shown = shown.borrow();
		if shown.live.len() > 1 {
			list.overlays.push(line(&shown.live, colour(COLOUR), 3.5));
		}
		for (n, points, anchor) in &shown.marks {
			let hot = shown.highlighted == Some(*n);
			let c = colour(if hot { HOT } else { COLOUR });
			if points.len() > 1 {
				list.overlays.push(line(points, c, if hot { 5.0 } else { 3.0 }));
			} else if let Some(p) = points.first() {
				list.overlays.push(Overlay::Points { space: Space::World, points: vec![lifted(*p)], color: c, size_px: if hot { 20.0 } else { 14.0 }, depth_test: false, pick: f::PickId(0) });
			}
			// the number badge (placeBadges): centred over its anchor, translate(-50%, -150%) of a 16 px badge
			let Some(p) = points.first().or(anchor.as_ref()) else { continue };
			let v = eye.project([p[0], p[1] + LIFT, p[2]]);
			if v[2] > 1.0 {
				continue;
			}
			let x = frame.x as f64 + ((v[0] + 1.0) / 2.0) * frame.shown.width as f64;
			let y = frame.y as f64 + ((1.0 - v[1]) / 2.0) * frame.shown.height as f64 - 16.0 * dpr;
			let at = [x as f32, y as f32, 0.0];
			list.overlays.push(Overlay::Points { space: Space::Screen, points: vec![at], color: c, size_px: (16.0 * dpr) as f32, depth_test: false, pick: f::PickId(0) });
			let ink = if hot { colour("#ffffff") } else { colour(INK) };
			list.overlays.push(Overlay::Text { space: Space::Screen, at, text: n.to_string(), size_px: (10.0 * dpr) as f32, color: ink, pick: f::PickId(0) });
		}
	});
}

fn points_of(v: Option<&Value>) -> Vec<V3> {
	v.and_then(Value::as_arr).map(|a| a.iter().map(xyz).filter(|p| p.iter().all(|x| x.is_finite())).collect()).unwrap_or_default()
}

/// One request.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let view = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
	match method {
		"annotate.marks" => {
			SHOWN.with(|shown| {
				let marks = params.get("marks").and_then(Value::as_arr).map(|a| a.iter().map(|m| (m.get("n").and_then(Value::as_f64).unwrap_or(0.0) as i64, points_of(m.get("points")), m.get("anchor").filter(|a| !a.is_null()).map(xyz))).collect()).unwrap_or_default();
				*shown.borrow_mut() = Shown { marks, live: points_of(params.get("live")), highlighted: params.get("highlighted").and_then(Value::as_f64).map(|n| n as i64) };
			});
			Ok(Value::Null)
		}
		"annotate.screen" => {
			let p = xyz(params.get("point").unwrap_or(&Value::Null));
			cc_view::page::surface::with_view(&view, |s| {
				let v = stage_of(s).eye.project(p);
				let k = |x: f64| cc_doc::math::round(x.clamp(0.0, 1.0) * 1000.0) / 1000.0;
				Value::obj(vec![("x", Value::Num(k((v[0] + 1.0) / 2.0))), ("y", Value::Num(k((1.0 - v[1]) / 2.0)))])
			})
		}
		"annotate.hit" => {
			let (x, y) = (num(params.get("x")), num(params.get("y")));
			cc_view::page::surface::with_view(&view, |s| hit_at(&stage_of(s), x, y))
		}
		"annotate.read" => {
			let screen: Vec<[f64; 2]> = params.get("screen").and_then(Value::as_arr).map(|a| a.iter().map(xy).collect()).unwrap_or_default();
			let samples: Vec<Sample> = params.get("hits").and_then(Value::as_arr).map(|a| a.iter().map(sample_of).collect()).unwrap_or_default();
			if screen.is_empty() || samples.is_empty() {
				return Err("annotate.read needs \"screen\" and \"hits\"".into());
			}
			let floor = params.get("floor").cloned().unwrap_or(Value::Arr(Vec::new()));
			cc_view::page::surface::with_view(&view, |s| read_pen(&stage_of(s), &screen, &samples, &floor))
		}
		"annotate.bone" => {
			let (x, y) = (num(params.get("x")), num(params.get("y")));
			let id = params.get("characterId").and_then(Value::as_str).unwrap_or("").to_string();
			cc_view::page::surface::with_view(&view, |s| {
				let st = stage_of(s);
				let Some(rig) = st.rig(&id) else { return Value::Null };
				let ray = st.ray(x, y);
				// the rig's own meshes under the ray (`raycaster.intersectObject(note.rig, true)[0]`), else its capsules
				let mesh = mesh_hits(&ray, &st.draw).into_iter().find(|h| st.draw.info[h.item].owner.get("characterPick").and_then(Value::as_str) == Some(id.as_str())).map(|h| h.point);
				let point = mesh.or_else(|| capsule_hit(&ray, rig).map(|(_, _, p)| p));
				point.and_then(|p| nearest_pose_bone(rig, p)).map_or(Value::Null, Value::str)
			})
		}
		other => Err(format!("\"{other}\" is not an annotate method")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn ray(o: V3, d: V3) -> Ray {
		Ray { origin: o, direction: normalize(d) }
	}

	/// Ray.distanceSqToSegment: a ray across a segment's middle, past its end, and parallel to it.
	#[test]
	fn ray_to_segment() {
		let (d, on_ray, on_seg) = distance_sq_to_segment(&ray([0.0, 1.0, -5.0], [0.0, 0.0, 1.0]), [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
		assert!((d - 1.0).abs() < 1e-12 && (on_ray[2]).abs() < 1e-12 && on_seg[0].abs() < 1e-12);
		let (d, _, on_seg) = distance_sq_to_segment(&ray([3.0, 0.0, -5.0], [0.0, 0.0, 1.0]), [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
		assert!((d - 4.0).abs() < 1e-12 && (on_seg[0] - 1.0).abs() < 1e-12);
		let (d, _, _) = distance_sq_to_segment(&ray([0.0, 2.0, 0.0], [1.0, 0.0, 0.0]), [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
		assert!((d - 4.0).abs() < 1e-12);
		// behind the ray's origin: the origin is the nearest point of the ray
		let (d, on_ray, _) = distance_sq_to_segment(&ray([0.0, 0.0, 1.0], [0.0, 0.0, 1.0]), [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
		assert!((d - 1.0).abs() < 1e-12 && on_ray == [0.0, 0.0, 1.0]);
	}

	/// closed(): a ring is a loop, a straight stroke is not, a figure eight crosses itself.
	#[test]
	fn loops_and_strokes() {
		let ring: Vec<[f64; 2]> = (0..=12).map(|i| { let a = i as f64 / 12.0 * std::f64::consts::TAU; [100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin()] }).collect();
		assert!(closed(&ring));
		let straight: Vec<[f64; 2]> = (0..10).map(|i| [i as f64 * 10.0, 0.0]).collect();
		assert!(!closed(&straight));
		let eight = [[0.0, 0.0], [40.0, 40.0], [40.0, 0.0], [0.0, 40.0], [-20.0, 60.0], [-40.0, 80.0]];
		assert!(closed(&eight));
		assert!(!closed(&ring[..5]));
		// a ring a twelfth short: its ends 27 px apart over a size of 141 px, not within 10%
		assert!(!closed(&ring[..12]));
	}

	#[test]
	fn polygon_and_tally() {
		let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
		assert!(in_polygon([5.0, 5.0], &square) && !in_polygon([15.0, 5.0], &square));
		let t = tally(&["a".into(), "b".into(), "b".into(), "a".into(), "c".into()]);
		assert_eq!(t.as_deref(), Some("a"), "equal counts: the first seen");
		assert_eq!(ordered(&[Value::str("x"), Value::Null, Value::str("y"), Value::str("x")]), Value::Arr(vec![Value::str("x"), Value::str("y")]));
		assert_eq!(face_of([0.0, 1.0, 0.0]), "top");
		assert_eq!(face_of([-1.0, 0.0, 0.0]), "left");
		assert_eq!(face_of([0.0, 0.0, -1.0]), "back");
	}

	/// A floor stroke 1 m along x: laid on the floor, measured 1 m by 0, its outline the two ends.
	#[test]
	fn drawing_on_the_floor() {
		let floor = Value::obj(vec![("type", Value::str("floor")), ("id", Value::Null)]);
		let samples: Vec<Sample> = (0..5).map(|i| Sample { point: [i as f64 * 0.25, 0.0, 0.5], hit: floor.clone(), normal: Some([0.0, 1.0, 0.0]), ray: None }).collect();
		let d = read_drawing(&samples, false);
		assert_eq!(d.path(&["extent_m", "x"]).and_then(Value::as_f64), Some(1.0));
		assert_eq!(d.path(&["extent_m", "z"]).and_then(Value::as_f64), Some(0.0));
		assert_eq!(d.get("outline").and_then(Value::as_arr).map(|a| a.len()), Some(2));
		assert_eq!(d.path(&["anchor", "x"]).and_then(Value::as_f64), Some(0.5));
		assert!(d.get("area_m2").is_none() && d.get("axes").is_none());
		// a closed square on an upright face: its area and the face's axes
		let wall = Value::obj(vec![("type", Value::str("object")), ("id", Value::str("box")), ("face", Value::str("front"))]);
		let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
		let samples: Vec<Sample> = square.iter().map(|p| Sample { point: [p[0], p[1], 2.0], hit: wall.clone(), normal: Some([0.0, 0.0, 1.0]), ray: None }).collect();
		let d = read_drawing(&samples, true);
		assert_eq!(d.get("area_m2").and_then(Value::as_f64), Some(1.0));
		assert!(d.get("axes").is_some());
		assert_eq!(d.path(&["surface", "face"]).and_then(Value::as_str), Some("front"));
	}

	#[test]
	fn simplify_keeps_the_corner() {
		let pts = [[0.0, 0.0], [0.5, 0.001], [1.0, 0.0], [1.0, 1.0]];
		assert_eq!(simplify_stroke(&pts, 64, 0.05), vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);
	}

	#[test]
	fn finger_names() {
		assert_eq!(finger("mixamorigLeftHandIndex2"), Some(("Left".into(), "Index".into(), '2')));
		assert_eq!(finger("mixamorigLeftHand"), None);
		assert_eq!(pose_entry("mixamorigLeftForeArm"), Some("lForeArm"));
	}
}
