//! Port of `src/object-gizmo.jsx` (964 lines at 251d40bb), lane screen-handles: the transform gizmo's pick proxies
//! (where each handle is), `getHandles` (`__gizmoHandles`), `pickHandle`, `beginDrag` and `applyDrag` with their
//! plane and axis math. The JS is the specification (PORT-screen.md). The drawn arrows and rings are the scene lane's
//! draw; only the invisible pick proxies (what a press hits) and the drag math are here.
//!
//! Not ported: the held-object path (held-object-edit.jsx: a take-drawn object's drag edits its motion; `held` is
//! always None here), surface snap (viewport-tools.js `surfaceSnap`, off by default and not reached by the corpus).

use super::object_gizmo_parts::*;
use super::object_patch::*;
use super::raycast::{intersect, Geometry, Mesh, Side};
use super::three::*;
use crate::types::{CamState, Rect};
use cc_doc::json::Value;
use cc_doc::math;
use std::rc::Rc;

/// GIZMO_LAYER (dualview.jsx) as a three.js layers mask.
pub const GIZMO_MASK: u32 = 1 << 5;

/// One gizmo instance as App.jsx mounts it: the object shown, the list a drag checks liveness against, the tool.
#[derive(Debug, Clone)]
pub struct Gizmo {
	pub object: Value,
	pub objects: Vec<Value>,
	pub mode: String,
	pub held: Option<Held>,
}

/// A registered pick proxy: its entry and mesh.
#[derive(Debug, Clone)]
pub struct Proxy {
	pub entry: Entry,
	pub mesh: Mesh,
}

thread_local! {
	static GEOMETRIES: Vec<Rc<Geometry>> = vec![
		Rc::new(Geometry::torus(RING_R, PICK_TUBE_R, 6, 32, math::PI * 2.0)),
		Rc::new(Geometry::torus(SCREEN_RING_R, PICK_TUBE_R, 6, 48, math::PI * 2.0)),
		Rc::new(Geometry::cylinder(PICK_SHAFT_R, PICK_SHAFT_R, ARROW_LEN + TIP_LEN, 8)),
		Rc::new(Geometry::plane(PLANE_SIZE * 1.5, PLANE_SIZE * 1.5)),
		Rc::new(Geometry::sphere(PICK_CORNER_R, 8, 6)),
		Rc::new(Geometry::sphere(PICK_CENTRE_R, 8, 6)),
	];
}
fn geometry(i: usize) -> Rc<Geometry> {
	GEOMETRIES.with(|g| g[i].clone())
}

/// The root group's scale (useFrame): constant on-screen size.
pub fn root_scale(cam: &Eye, origin: V3) -> f64 {
	0.2625f64.max(distance(cam.position(), origin) * SCREEN_SCALE)
}

fn euler_m4(e: V3) -> M4 {
	rotation_from_quat(quat_from_euler(e, "XYZ"))
}
fn translate_m4(p: V3) -> M4 {
	compose(p, QI, [1.0, 1.0, 1.0])
}

impl Gizmo {
	/// The pick proxies the gizmo registers for `cam` (the order of the JS's keyed registration: axes, then the
	/// screen ring, the plane squares or the corners and the centre).
	pub fn proxies(&self, cam: &Eye) -> Vec<Proxy> {
		let origin = gizmo_origin(&self.object, self.held.as_ref());
		let turn = gizmo_turn(self.held.as_ref(), &self.mode);
		let s = root_scale(cam, origin);
		let root = compose(origin, turn.unwrap_or(QI), [s, s, s]);
		let mesh = |entry: Entry, g: usize, world: M4, side: Side| Proxy { entry, mesh: Mesh { geometry: geometry(g), world, layers: GIZMO_MASK, side, key: handle_key(&entry) } };
		let mut out = Vec::new();
		// the eye in the gizmo's own frame (useFrame), for the rings' near/far split
		let mut eye = cam.direction();
		if let Some(t) = turn {
			eye = apply_quat(eye, quat_invert(t));
		}
		for (axis, dir) in AXES {
			let q = quat_from_unit_vectors([0.0, 1.0, 0.0], dir);
			let group = mul(&root, &rotation_from_quat(q));
			if self.mode == "rotate" {
				let (u, v) = (apply_quat([1.0, 0.0, 0.0], q), apply_quat([0.0, 0.0, 1.0], q));
				let phi = math::atan2(-dot(eye, v), -dot(eye, u));
				let ring = mul(&group, &euler_m4([math::PI / 2.0, 0.0, phi]));
				out.push(mesh(Entry::Axis(axis), 0, ring, Side::Front));
			} else {
				let world = mul(&group, &translate_m4([0.0, (ARROW_LEN + TIP_LEN) / 2.0, 0.0]));
				out.push(mesh(Entry::Axis(axis), 2, world, Side::Front));
			}
		}
		if self.mode == "rotate" {
			let mut q = cam.quaternion;
			if let Some(t) = turn {
				q = quat_mul(quat_invert(t), q);
			}
			out.push(mesh(Entry::Screen, 1, mul(&root, &rotation_from_quat(q)), Side::Front));
		}
		if self.mode == "move" {
			for plane in PLANES {
				let mut position = [0.0; 3];
				for a in plane.axes {
					position[match a {
						"x" => 0,
						"y" => 1,
						_ => 2,
					}] = PLANE_OFFSET;
				}
				let rotation = match plane.normal {
					"y" => [-math::PI / 2.0, 0.0, 0.0],
					"x" => [0.0, math::PI / 2.0, 0.0],
					_ => [0.0, 0.0, 0.0],
				};
				let group = mul(&root, &compose(position, quat_from_euler(rotation, "XYZ"), [1.0, 1.0, 1.0]));
				out.push(mesh(Entry::Plane(plane), 3, group, Side::Double));
			}
		}
		if self.mode == "scale" && self.object.get("renderer").and_then(Value::as_str) == Some("cutout") {
			let half_w = self.object.path(&["footprint", "width"]).and_then(Value::as_f64).unwrap_or(0.0) / 2.0;
			let half_h = self.object.get("height").and_then(Value::as_f64).unwrap_or(0.0) / 2.0;
			if half_w > 0.0 && half_h > 0.0 {
				// JS: rootRef.current.scale.x at render time (the last drawn frame's); here the current camera's
				let unit = if s != 0.0 { s } else { 1.0 };
				let yaw = (self.object.get("rot").and_then(Value::as_f64).unwrap_or(0.0) * math::PI) / 180.0;
				for corner in CARD_CORNERS {
					let out_x = (corner.sx * half_w) / unit;
					let p = [out_x * math::cos(yaw), (corner.sy * half_h) / unit, -out_x * math::sin(yaw)];
					out.push(mesh(Entry::Corner(corner), 4, mul(&root, &translate_m4(p)), Side::Front));
				}
			}
		}
		if self.mode == "scale" {
			out.push(mesh(Entry::Centre, 5, root, Side::Front));
		}
		out
	}
}

/// `imageRect(bounds)` for the editor view (shotAspect null): the pane itself.
/// JOIN NOTE: looking through the shot camera letterboxes the rect (`fitAspect`, screen-camera's shot-frame.js).
pub fn image_rect(pane: &Rect) -> Rect {
	*pane
}

/// `toNdc(event)`: the pointer inside the drawn rect, or None outside it.
pub fn to_ndc(pane: &Rect, x: f64, y: f64) -> Option<[f64; 2]> {
	if pane[2] < 2.0 || pane[3] < 2.0 {
		return None;
	}
	let r = image_rect(pane);
	let ndc = [((x - r[0]) / r[2]) * 2.0 - 1.0, -((y - r[1]) / r[3]) * 2.0 + 1.0];
	(ndc[0].abs() <= 1.0 && ndc[1].abs() <= 1.0).then_some(ndc)
}

/// `getHandles()`: each proxy's key and its centre on screen.
pub fn get_handles(g: &Gizmo, cam: &CamState, pane: &Rect) -> Vec<(String, f64, f64)> {
	let eye = Eye::of(cam);
	let rect = image_rect(pane);
	g.proxies(&eye)
		.iter()
		.map(|p| {
			let point = eye.project(position_of(&p.mesh.world));
			(handle_key(&p.entry), rect[0] + ((point[0] + 1.0) / 2.0) * rect[2], rect[1] + ((1.0 - point[1]) / 2.0) * rect[3])
		})
		.collect()
}

/// `pickHandle(event)`: the handle under the pointer (a corner wins over the centre's fat sphere).
pub fn pick_handle(g: &Gizmo, cam: &CamState, pane: &Rect, x: f64, y: f64) -> Option<Entry> {
	let ndc = to_ndc(pane, x, y)?;
	let eye = Eye::of(cam);
	let ray = eye.ray(ndc);
	let proxies = g.proxies(&eye);
	let meshes: Vec<Mesh> = proxies.iter().map(|p| p.mesh.clone()).collect();
	let hits = intersect(&ray, &meshes, GIZMO_MASK);
	if hits.is_empty() {
		return None;
	}
	if let Some(h) = hits.iter().find(|h| matches!(proxies[h.mesh].entry, Entry::Corner(_))) {
		return Some(proxies[h.mesh].entry);
	}
	Some(proxies[hits[0].mesh].entry)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragMode {
	Move,
	Rotate,
	Scale,
	Corner,
}

/// The held drag (`dragRef.current`).
#[derive(Debug, Clone)]
pub struct Drag {
	pub mode: DragMode,
	pub id: String,
	/// `axis`: "x", "y", "z", "screen", or None (the centre, a plane, a corner).
	pub axis: Option<String>,
	pub plane: Plane,
	pub plane_axes: Option<[&'static str; 2]>,
	pub dir: V3,
	pub tangent: V3,
	pub binormal: V3,
	pub last_angle: f64,
	pub turned: f64,
	pub origin: V3,
	pub start_along: f64,
	pub reference: f64,
	pub hit_start: V3,
	pub corner: Option<Corner>,
	pub right: V3,
	pub up: V3,
	pub start_width: f64,
	pub start_height: f64,
	pub start: Value,
	/// Whether the coordinator issued a token (`onDragStart` returned one).
	pub token: bool,
	/// The handle's key (`setActiveHandle(handleKey(...))`).
	pub key: String,
}

/// `beginDrag(kind, axis, dir, camera)`: the drag a press on `entry` starts, or None (no plane hit, no leverage).
pub fn begin_drag(g: &Gizmo, entry: Entry, cam: &CamState, pane: &Rect, x: f64, y: f64, token: bool) -> Option<Drag> {
	let shown = &g.object;
	let shown_id = shown.get("id").and_then(Value::as_str).unwrap_or("").to_string();
	let live = g.objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(shown_id.as_str())).unwrap_or(shown).clone();
	let eye = Eye::of(cam);
	let ray = eye.ray(to_ndc(pane, x, y)?);
	let origin = gizmo_origin(shown, g.held.as_ref());
	let look = eye.direction();
	let kind = match entry {
		Entry::Corner(_) => "corner",
		Entry::Plane(_) => "plane",
		_ => g.mode.as_str(),
	};
	let (axis, dir): (Option<String>, Option<V3>) = match entry {
		Entry::Axis(a) => (Some(a.to_string()), Some(axis_vector(a))),
		Entry::Screen => (Some("screen".into()), None),
		_ => (None, None),
	};
	let mut d = Drag {
		mode: DragMode::Move,
		id: live.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
		axis: axis.clone(),
		plane: Plane { normal: [0.0, 1.0, 0.0], constant: 0.0 },
		plane_axes: None,
		dir: [0.0; 3],
		tangent: [0.0; 3],
		binormal: [0.0; 3],
		last_angle: 0.0,
		turned: 0.0,
		origin,
		start_along: 0.0,
		reference: 0.0,
		hit_start: [0.0; 3],
		corner: None,
		right: [0.0; 3],
		up: [0.0; 3],
		start_width: 0.0,
		start_height: 0.0,
		start: live.clone(),
		token,
		// JS `setActiveHandle(handleKey({ axis, plane, corner }))` with beginDrag's own `plane`: the drag's
		// THREE.Plane (built by every kind), not the PLANES entry, so a plane square or the centre knob keys as
		// "plane:undefined" and never turns yellow (ported as it is: measured on edit-gizmo.mjs's press shows).
		key: match entry {
			Entry::Corner(_) => handle_key(&entry),
			_ => axis.clone().unwrap_or_else(|| "plane:undefined".into()),
		},
	};
	match kind {
		"rotate" => {
			let turn = gizmo_turn(g.held.as_ref(), kind);
			let spin = if axis.as_deref() == Some("screen") {
				look
			} else if let Some(t) = turn {
				apply_quat(dir.unwrap_or([f64::NAN; 3]), t)
			} else {
				dir.unwrap_or([f64::NAN; 3])
			};
			let plane = Plane::from_normal_and_point(spin, origin);
			let hit = ray.intersect_plane(&plane)?;
			let tangent = normalize(cross([spin[1], spin[2], spin[0]], spin));
			let binormal = normalize(cross(spin, tangent));
			let offset = sub(hit, origin);
			if length_sq(offset) < 1e-8 {
				return None;
			}
			d.mode = DragMode::Rotate;
			d.tangent = tangent;
			d.binormal = binormal;
			d.last_angle = math::atan2(dot(offset, binormal), dot(offset, tangent));
			d.dir = spin;
			d.plane = plane;
		}
		"scale" => {
			let drag_dir = match dir {
				Some(v) if axis.is_some() => v,
				_ => normalize(cross(look, [0.0, 1.0, 0.0])),
			};
			let normal = normalize(cross(cross(drag_dir, look), drag_dir));
			let plane = Plane::from_normal_and_point(normal, origin);
			let hit = ray.intersect_plane(&plane)?;
			let start_along = dot(sub(hit, origin), drag_dir);
			let s = root_scale(&eye, origin);
			d.mode = DragMode::Scale;
			d.dir = drag_dir;
			d.start_along = start_along;
			d.reference = if start_along.abs() < 0.05 { s * ARROW_LEN } else { start_along };
			d.plane = plane;
		}
		"corner" => {
			let Entry::Corner(corner) = entry else { return None };
			let yaw = (shown.get("rot").and_then(Value::as_f64).unwrap_or(0.0) * math::PI) / 180.0;
			let right = [math::cos(yaw), 0.0, -math::sin(yaw)];
			let up = [0.0, 1.0, 0.0];
			let normal = normalize(cross(right, up));
			let plane = Plane::from_normal_and_point(normal, origin);
			let hit = ray.intersect_plane(&plane)?;
			let start_width = live.path(&["footprint", "width"]).and_then(Value::as_f64).unwrap_or(0.0);
			let start_height = live.get("height").and_then(Value::as_f64).unwrap_or(0.0);
			if !(start_width > 0.0) || !(start_height > 0.0) {
				return None;
			}
			let offset = sub(hit, origin);
			let along = dot(offset, right) * corner.sx + dot(offset, up) * corner.sy;
			let half_diagonal = (start_width + start_height) / 4.0;
			d.mode = DragMode::Corner;
			d.corner = Some(corner);
			d.right = right;
			d.up = up;
			d.start_along = along;
			d.reference = if along.abs() < 0.05 { half_diagonal } else { along };
			d.start_width = start_width;
			d.start_height = start_height;
			d.plane = plane;
		}
		"plane" => {
			let Entry::Plane(p) = entry else { return None };
			let plane = Plane::from_normal_and_point(axis_vector(p.normal), origin);
			let hit = ray.intersect_plane(&plane)?;
			d.mode = DragMode::Move;
			d.plane_axes = Some(p.axes);
			d.hit_start = hit;
			d.plane = plane;
		}
		_ => {
			let v = dir.unwrap_or([f64::NAN; 3]);
			let normal = normalize(cross(cross(v, look), v));
			let plane = Plane::from_normal_and_point(normal, origin);
			let hit = ray.intersect_plane(&plane)?;
			d.mode = DragMode::Move;
			d.dir = v;
			d.hit_start = hit;
			d.plane = plane;
		}
	}
	Some(d)
}

/// `applyDrag(event)`: the patch one pointer move writes, as `(id, patch)`, or None (pointer off the pane, ray
/// parallel to the drag plane, the record gone, a patch the JS refuses).
pub fn apply_drag(g: &Gizmo, drag: &mut Drag, cam: &CamState, pane: &Rect, x: f64, y: f64, ctrl_or_meta: bool, snap_on: bool) -> Option<(String, Patch)> {
	let eye = Eye::of(cam);
	let ray = eye.ray(to_ndc(pane, x, y)?);
	let hit = ray.intersect_plane(&drag.plane)?;
	let live = g.objects.iter().any(|o| o.get("id").and_then(Value::as_str) == Some(drag.id.as_str())) || g.object.get("id").and_then(Value::as_str) == Some(drag.id.as_str());
	if !live {
		return None;
	}
	let snapping = snap_on != ctrl_or_meta;
	match drag.mode {
		DragMode::Rotate => {
			let delta = sub(hit, drag.origin);
			let angle = math::atan2(dot(delta, drag.binormal), dot(delta, drag.tangent));
			drag.turned += wrap_angle(((angle - drag.last_angle) * 180.0) / math::PI);
			drag.last_angle = angle;
			let snap = if snapping { ROTATE_SNAP } else { 0.0 };
			let patch = if drag.axis.as_deref() == Some("screen") {
				screen_rotate_patch(&drag.start, drag.dir, drag.turned, snap)
			} else {
				rotate_patch(&drag.start, drag.axis.as_deref().unwrap_or(""), drag.turned, snap)
			};
			patch.map(|p| (drag.id.clone(), p))
		}
		DragMode::Corner => {
			let offset = sub(hit, drag.origin);
			let corner = drag.corner?;
			let along = dot(offset, drag.right) * corner.sx + dot(offset, drag.up) * corner.sy;
			let factor = 0.02f64.max(1.0 + (along - drag.start_along) / drag.reference);
			let height = 0.05f64.max(drag.start_height * factor);
			let width = 0.05f64.max(drag.start_width * factor);
			let patch = if snapping {
				vec![("height".into(), math::round(height * 20.0) / 20.0), ("width".into(), math::round(width * 20.0) / 20.0)]
			} else {
				vec![("height".into(), height), ("width".into(), width)]
			};
			Some((drag.id.clone(), patch))
		}
		DragMode::Scale => {
			let travel = dot(sub(hit, drag.origin), drag.dir) - drag.start_along;
			let factor = 1.0 + travel / drag.reference;
			let start_width = if drag.start.get("renderer").and_then(Value::as_str) == Some("cutout") {
				drag.start.path(&["footprint", "width"]).and_then(Value::as_f64).unwrap_or(0.0)
			} else {
				0.0
			};
			if drag.axis.as_deref() == Some("x") && start_width > 0.0 {
				let width = 0.05f64.max(start_width * factor.max(0.01));
				return Some((drag.id.clone(), vec![("width".into(), if snapping { math::round(width * 20.0) / 20.0 } else { width })]));
			}
			scale_patch(&drag.start, drag.axis.as_deref(), factor, if snapping { SCALE_SNAP } else { 0.0 }).map(|p| (drag.id.clone(), p))
		}
		DragMode::Move => {
			let delta = sub(hit, drag.hit_start);
			let snap = if snapping { TRANSLATE_SNAP } else { 0.0 };
			if let Some(axes) = drag.plane_axes {
				let mut patch: Patch = vec![];
				for a in axes {
					if let Some(p) = translate_patch(&drag.start, a, dot(delta, axis_vector(a)), snap) {
						for (k, v) in p {
							patch.retain(|(key, _)| *key != k);
							patch.push((k, v));
						}
					}
				}
				return Some((drag.id.clone(), patch));
			}
			translate_patch(&drag.start, drag.axis.as_deref().unwrap_or(""), dot(delta, drag.dir), snap).map(|p| (drag.id.clone(), p))
		}
	}
}

/// object-travel.js `wrapDegrees`.
fn wrap_degrees(value: f64) -> f64 {
	let wrapped = (((value + 180.0) % 360.0) + 360.0) % 360.0 - 180.0;
	if wrapped == -180.0 {
		180.0
	} else {
		wrapped
	}
}

/// App.jsx `gizmoSceneObject`: the selected record as it is DRAWN at `frame` (object-travel.js `sceneObjectsAt`
/// over the take's object tracks: a routed or take-carried record, or one under a travelling parent, stands where
/// its travel matrix puts it, its yaw or XYZ turn read back by `recordAt`). The gizmo stands on it; drags still
/// read the authored record. An attached prop and an unmoved record are returned as they are.
/// JOIN NOTE (bind-input, handles/mod.rs `primary_gizmo`): hand the primary gizmo this record so the pickers stand
/// where the gizmo is drawn (furniture/gizmo.rs draws on it).
pub fn drawn_record(doc: &Value, frame: u32, object: &Value) -> Value {
	use crate::scene::object_travel::{scene_object_travel_matrix_at, Tracks};
	use crate::scene::three_object as t;
	let scene = doc.get("scene").unwrap_or(&Value::Null);
	let authored = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let characters = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
	let frame_count = scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).filter(|f| f.is_finite()).unwrap_or(0.0);
	let Some(id) = object.get("id").and_then(Value::as_str) else { return object.clone() };
	if object.get("attach").map_or(false, |a| !a.is_null()) {
		return object.clone();
	}
	let owned = crate::scene::props::cast_tracks(characters);
	let Some(m) = scene_object_travel_matrix_at(authored, id, frame as f64, &Tracks(&owned), frame_count) else { return object.clone() };
	let (p, q, _) = t::decompose(&m);
	let mut next = object.clone();
	next.set("x", Value::Num(p[0]));
	next.set("y", Value::Num(p[1]));
	next.set("z", Value::Num(p[2]));
	let zero = |k: &str| object.get(k).and_then(Value::as_f64).unwrap_or(0.0) == 0.0;
	let deg = math::PI / 180.0;
	if zero("rotX") && zero("rotZ") && q[0].abs() < 1e-9 && q[2].abs() < 1e-9 {
		next.set("rot", Value::Num(wrap_degrees((2.0 * math::atan2(q[1], q[3])) / deg)));
	} else {
		let e = super::three::euler_xyz_from_quat(q);
		next.set("rotX", Value::Num(e[0] / deg));
		next.set("rot", Value::Num(e[1] / deg));
		next.set("rotZ", Value::Num(e[2] / deg));
	}
	next
}
