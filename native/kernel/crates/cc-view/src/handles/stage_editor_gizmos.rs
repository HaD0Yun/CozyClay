//! Port of `src/stage-editor-gizmos.jsx` (1227 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Ported: `KeyLightPuck`'s press, drag and pick surfaces (the sun every editor view shows), and the gizmo-layer
//! press claims of App.jsx's editor handles (`dotClaims`). Not ported (stubs below): `ShotCameraGhost` (a pick target
//! the recorded pick answers), `CameraRailScenePreview`, `GizmoLabel` (drawn only), `ObjectPathHandles` and
//! `CraneHandles` (routes and crane marks: no case reaches them), `ShotPathPreview` (drawn only).
#![allow(dead_code, unused_imports)]

use super::object_gizmo::{to_ndc, GIZMO_MASK};
use super::raycast::{intersect, Geometry, Mesh, Side};
use super::three::*;
use super::HandleCtx;
use cc_doc::json::Value;
use cc_doc::math;
use std::rc::Rc;

thread_local! {
	static PUCK: Vec<Rc<Geometry>> = vec![
		Rc::new(Geometry::sphere(0.16, 20, 16)),
		Rc::new(Geometry::cylinder(0.014, 0.014, 0.1, 6)),
		Rc::new(Geometry::sphere(0.42, 12, 10)),
	];
}

/// The sun's pick surfaces (all marked `keyLightPick`), in the group at the key light.
fn puck_meshes(key: V3) -> Vec<Mesh> {
	PUCK.with(|g| {
		let group = compose(key, QI, [1.0, 1.0, 1.0]);
		let m = |geo: &Rc<Geometry>, local: M4| Mesh { geometry: geo.clone(), world: mul(&group, &local), layers: GIZMO_MASK, side: Side::Front, key: "keyLightPick".into() };
		let mut out = vec![m(&g[0], IDENTITY)];
		for i in 0..8 {
			let angle = (i as f64 / 8.0) * math::PI * 2.0;
			let local = compose([math::cos(angle) * 0.27, math::sin(angle) * 0.27, 0.0], quat_from_euler([0.0, 0.0, angle + math::PI / 2.0], "XYZ"), [1.0, 1.0, 1.0]);
			out.push(m(&g[1], local));
		}
		out.push(m(&g[2], IDENTITY));
		out
	})
}

/// Whether the sun is drawn: `visible={!preview && !lookThroughShot && !sculptMode}` (the editor view).
fn puck_visible(ctx: &HandleCtx) -> bool {
	!ctx.setup.look_through_shot
}

fn key_light_of(ctx: &HandleCtx) -> Option<V3> {
	let kl = super::edits::key_light(ctx.doc)?;
	let n = |k: &str| super::edits::num(kl, k).unwrap_or(f64::NAN);
	Some([n("x"), n("y"), n("z")])
}

/// The nearest sun surface under a window pixel, through the pane (the puck's own `rayFrom`): the hit point.
pub fn puck_hit(ctx: &HandleCtx, x: f64, y: f64) -> Option<V3> {
	if !puck_visible(ctx) {
		return None;
	}
	let key = key_light_of(ctx)?;
	let ndc = to_ndc(&ctx.setup.main_pane, x, y)?;
	let ray = Eye::of(ctx.view).ray(ndc);
	intersect(&ray, &puck_meshes(key), GIZMO_MASK).first().map(|h| h.point)
}

/// object-gizmo.jsx `dotClaims`: a press on the sun (or a route or crane dot: not ported) outranks a gizmo handle.
pub fn dot_claims(ctx: &HandleCtx, x: f64, y: f64) -> bool {
	puck_hit(ctx, x, y).is_some()
}

/// The sun's drag (`dragRef.current`): where it started, the camera-facing plane through it, the first hit.
#[derive(Debug, Clone)]
pub struct PuckDrag {
	pub start: V3,
	pub plane: Plane,
	pub hit_start: V3,
	pub moved: bool,
}

/// `KeyLightPuck` onDown: a press on the sun selects the light and starts a free drag on the camera-facing plane.
pub fn puck_down(ctx: &HandleCtx, x: f64, y: f64) -> Option<PuckDrag> {
	puck_hit(ctx, x, y)?;
	let start = key_light_of(ctx)?;
	let eye = Eye::of(ctx.view);
	let plane = Plane::from_normal_and_point(eye.direction(), start);
	let ray = eye.ray(to_ndc(&ctx.setup.main_pane, x, y)?);
	let hit_start = ray.intersect_plane(&plane)?;
	Some(PuckDrag { start, plane, hit_start, moved: false })
}

/// `KeyLightPuck` onMove: the key light's new place, `{ x, y, z }`.
pub fn puck_move(drag: &mut PuckDrag, ctx: &HandleCtx, x: f64, y: f64) -> Option<Vec<(String, f64)>> {
	let ray = Eye::of(ctx.view).ray(to_ndc(&ctx.setup.main_pane, x, y)?);
	let world = ray.intersect_plane(&drag.plane)?;
	drag.moved = true;
	Some(vec![
		("x".into(), drag.start[0] + (world[0] - drag.hit_start[0])),
		("y".into(), drag.start[1] + (world[1] - drag.hit_start[1])),
		("z".into(), drag.start[2] + (world[2] - drag.hit_start[2])),
	])
}

/// JS component `ShotCameraGhost`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn shot_camera_ghost(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ShotCameraGhost")
}

/// JS component `CameraRailScenePreview`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn camera_rail_scene_preview(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx CameraRailScenePreview")
}

/// JS component `GizmoLabel`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn gizmo_label(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx GizmoLabel")
}

/// JS component `ObjectPathHandles`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn object_path_handles(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ObjectPathHandles")
}

/// JS component `CraneHandles`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn crane_handles(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx CraneHandles")
}

/// JS component `ShotPathPreview`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn shot_path_preview(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ShotPathPreview")
}

// ---------------------------------------------------------------------------------------------------------------
// ObjectPathHandles and CraneHandles: the presses, drags and keys of a route's and a crane's marks in the 3D view
// (lane bind-furniture-stage). The meshes they pick are the ones furniture/route_handles.rs and
// furniture/crane_marks.rs draw; the pick is the components' own ray against them (GIZMO_LAYER), through the pane.

use super::rail_dot_drag::{floor_drag_start, prepare_rail_bend, Bend, Control};
use super::three::{Plane, Ray};
use crate::scene::object_path::{self as op, Mark, ObjectPath};
use crate::types::CamState;

/// stage-editor-gizmos.jsx constants.
const PATH_LINE_PICK_PX: f64 = 14.0;
const PATH_MARK_CLEARANCE: f64 = op::MARK_GAP + 0.01;
const MAX_PATH_POINTS: f64 = op::MAX_PATH_POINTS as f64;
const MAX_PATH_MARKS: usize = op::MAX_PATH_MARKS;
const CRANE_ARROW_LEN: f64 = 0.5;
const CRANE_AXES: [(&str, V3); 3] = [("x", [1.0, 0.0, 0.0]), ("y", [0.0, 1.0, 0.0]), ("z", [0.0, 0.0, 1.0])];

thread_local! {
	static MARK_GEOS: Vec<Rc<Geometry>> = vec![
		Rc::new(Geometry::sphere(0.085, 16, 12)),
		Rc::new(Geometry::sphere(0.24, 10, 8)),
		Rc::new(Geometry::cylinder(0.09, 0.09, CRANE_ARROW_LEN + 0.14, 8)),
	];
}

/// The pane's own ray (`rayFrom`): the pointer over the pane's bounds, inside it.
fn ray_from(view: &CamState, pane: &[f64; 4], x: f64, y: f64) -> Option<Ray> {
	if pane[2] < 2.0 || pane[3] < 2.0 {
		return None;
	}
	let ndc = [((x - pane[0]) / pane[2]) * 2.0 - 1.0, -((y - pane[1]) / pane[3]) * 2.0 + 1.0];
	if ndc[0].abs() > 1.0 || ndc[1].abs() > 1.0 {
		return None;
	}
	Some(Eye::of(view).ray(ndc))
}

/// `paneProject(world, pane, camera)`: a world point in the pane's client pixels, None behind the camera.
fn pane_project(view: &CamState, pane: &[f64; 4], p: V3) -> Option<(f64, f64)> {
	let q = Eye::of(view).project(p);
	(q[2] <= 1.0).then(|| (pane[0] + ((q[0] + 1.0) / 2.0) * pane[2], pane[1] + ((1.0 - q[1]) / 2.0) * pane[3]))
}

/// The marks' pick surfaces (the dot, then the halo, per mark) and the selected mark's arrow grab cylinders.
fn mark_meshes(marks: &[Option<V3>], selected: Option<usize>, arrows: bool, eye: V3, key: &str, axis_key: &str) -> Vec<Mesh> {
	MARK_GEOS.with(|g| {
		let mut out = Vec::new();
		if let (true, Some(Some(at))) = (arrows, selected.and_then(|i| marks.get(i))) {
			let s = 0.35f64.max(math::sqrt((eye[0] - at[0]).powi(2) + (eye[1] - at[1]).powi(2) + (eye[2] - at[2]).powi(2)) * 0.16);
			let gizmo = compose(*at, QI, [s, s, s]);
			for (axis, dir) in CRANE_AXES {
				let group = mul(&gizmo, &compose([0.0; 3], quat_from_unit_vectors([0.0, 1.0, 0.0], dir), [1.0; 3]));
				let local = compose([0.0, (CRANE_ARROW_LEN + 0.14) / 2.0 + 0.08, 0.0], QI, [1.0; 3]);
				out.push(Mesh { geometry: g[2].clone(), world: mul(&group, &local), layers: GIZMO_MASK, side: Side::Front, key: format!("{axis_key}:{axis}") });
			}
		}
		for (i, at) in marks.iter().enumerate() {
			let Some(at) = at else { continue };
			let w = compose(*at, QI, [1.0; 3]);
			out.push(Mesh { geometry: g[0].clone(), world: w, layers: GIZMO_MASK, side: Side::Front, key: format!("{key}:{i}") });
			out.push(Mesh { geometry: g[1].clone(), world: w, layers: GIZMO_MASK, side: Side::Front, key: format!("{key}:{i}") });
		}
		out
	})
}

fn first_with<'a>(hits: &[super::raycast::Hit], meshes: &'a [Mesh], prefix: &str) -> Option<&'a str> {
	hits.iter().map(|h| meshes[h.mesh].key.as_str()).find(|k| k.starts_with(prefix)).and_then(|k| k.split(':').nth(1))
}

// ---- routes ----

/// What ObjectPathHandles reads of the page for a route: the route (`routeOwner.path`), the selected mark, the tool,
/// the editor camera and the pane.
pub struct RouteCtx<'a> {
	pub path: &'a Value,
	pub selected: Option<usize>,
	pub mode: &'a str,
	pub view: &'a CamState,
	pub pane: [f64; 4],
}

impl RouteCtx<'_> {
	fn route(&self) -> ObjectPath {
		crate::furniture::route_handles::as_path(self.path)
	}
	fn marks(&self) -> Vec<Option<V3>> {
		let route = self.route();
		op::path_mark_fractions(self.path).iter().map(|t| op::path_point_at_fraction(&route, *t).map(|p| [p.x, p.y, p.z])).collect()
	}
	fn meshes(&self) -> Vec<Mesh> {
		mark_meshes(&self.marks(), self.selected, self.mode != "rotate", self.view.position, "pathIndex", "pathAxis")
	}
	fn controls(&self) -> Vec<Control> {
		self.path.get("points").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|p| Control { x: num(p, "x"), y: p.get("y").and_then(Value::as_f64), z: num(p, "z") }).collect()
	}
	/// `prepareBend(s, index)`.
	fn prepare_bend(&self, index: usize) -> Option<(op::P3, Vec<f64>, Bend)> {
		let fractions = op::path_mark_fractions(self.path);
		let base = op::path_point_at_fraction(&self.route(), *fractions.get(index)?)?;
		let bend = prepare_rail_bend(&self.controls(), Control { x: base.x, y: Some(base.y), z: base.z }, &fractions, index, MAX_PATH_POINTS)?;
		Some((base, fractions, bend))
	}
	/// `nearestPathFraction(path, paneScreen, x, y)`: (distance in pixels, fraction).
	fn nearest_on_screen(&self, x: f64, y: f64) -> Option<(f64, f64)> {
		let points = crate::furniture::route_handles::route_points(self.path);
		let curve = op::path_curve(&points);
		if curve.length <= 1e-9 {
			return None;
		}
		let mut best: Option<(f64, f64)> = None;
		let mut prev: Option<((f64, f64), usize)> = None;
		for (i, p) in curve.points.iter().enumerate() {
			let screen = pane_project(self.view, &self.pane, [p.x, p.y, p.z]);
			if let (Some(s), Some((ps, pi))) = (screen, prev) {
				let (dx, dy) = (s.0 - ps.0, s.1 - ps.1);
				let len_sq = dx * dx + dy * dy;
				let w = if len_sq < 1e-12 { 0.0 } else { (((x - ps.0) * dx + (y - ps.1) * dy) / len_sq).clamp(0.0, 1.0) };
				let d = math::hypot(ps.0 + dx * w - x, ps.1 + dy * w - y);
				if best.map_or(true, |b| d < b.0) {
					let distance = curve.cumulative[pi] + (curve.cumulative[i] - curve.cumulative[pi]) * w;
					best = Some((d, distance / curve.length));
				}
			}
			prev = screen.map(|s| (s, i));
		}
		best
	}
}

fn num(v: &Value, k: &str) -> f64 {
	v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// A drag ObjectPathHandles holds (`dragRef.current`).
#[derive(Debug, Clone)]
pub struct RouteDrag {
	pub axis: Option<V3>,
	pub index: usize,
	pub slide: bool,
	pub plane: Plane,
	pub hit_start: V3,
	pub base: V3,
	pub fractions: Vec<f64>,
	pub marks: Vec<Mark>,
	pub bend: Bend,
	pub recorded: bool,
}

/// What a press did: the press was taken (no camera, no deselect), the mark it selected, the drag it began.
#[derive(Debug, Clone, Default)]
pub struct RoutePress {
	pub taken: bool,
	pub select: Option<usize>,
	pub drag: Option<RouteDrag>,
}

/// ObjectPathHandles `onDown` (left button). The lean rings' drag (rotate tool) is not ported: a press there is
/// not taken here.
pub fn route_down(ctx: &RouteCtx, x: f64, y: f64, shift: bool) -> RoutePress {
	let mut out = RoutePress::default();
	let Some(ray) = ray_from(ctx.view, &ctx.pane, x, y) else { return out };
	let meshes = ctx.meshes();
	let hits = intersect(&ray, &meshes, GIZMO_MASK);
	if let (Some(axis), Some(sel)) = (first_with(&hits, &meshes, "pathAxis:"), ctx.selected) {
		let Some((base, fractions, bend)) = ctx.prepare_bend(sel) else { return out };
		let origin = [base.x, base.y, base.z];
		let dir = CRANE_AXES.iter().find(|(a, _)| *a == axis).map(|(_, d)| *d).unwrap();
		let eye = Eye::of(ctx.view).direction();
		let normal = cross(cross(dir, eye), dir);
		if dot(normal, normal) < 1e-6 {
			return out;
		}
		let plane = Plane::from_normal_and_point(normalize(normal), origin);
		let Some(hit_start) = ray.intersect_plane(&plane) else { return out };
		out.taken = true;
		out.drag = Some(RouteDrag { axis: Some(dir), index: sel, slide: false, plane, hit_start, base: origin, fractions, marks: op::path_marks(ctx.path), bend, recorded: false });
		return out;
	}
	let Some(index) = first_with(&hits, &meshes, "pathIndex:").and_then(|i| i.parse::<usize>().ok()) else {
		// a press on the route itself (the line proxy: within 14 px of the drawn curve) is taken too
		let ahead = ray.at(1f64.max(ctx.view.near * 2.0));
		if let Some(p) = pane_project(ctx.view, &ctx.pane, ahead) {
			if ctx.nearest_on_screen(p.0, p.1).is_some_and(|(d, _)| d <= PATH_LINE_PICK_PX) {
				out.taken = true;
			}
		}
		return out;
	};
	let Some((base, fractions, bend)) = ctx.prepare_bend(index) else { return out };
	let origin = [base.x, base.y, base.z];
	let plane = Plane::from_normal_and_point(Eye::of(ctx.view).direction(), origin);
	let Some(hit_start) = ray.intersect_plane(&plane) else { return out };
	out.taken = true;
	out.select = Some(index);
	let slide = shift && index > 0 && index < fractions.len() - 1;
	out.drag = Some(RouteDrag { axis: None, index, slide, plane, hit_start, base: origin, fractions, marks: op::path_marks(ctx.path), bend, recorded: false });
	out
}

/// The patch a drag move sends (`onChangePath`), merged into the route (`{ ...path, ...patch }`).
pub enum RoutePatch {
	Points(Vec<Control>),
	Marks(Vec<Mark>),
}

/// ObjectPathHandles `onMove` during a drag: the patch, and whether this move opens the gesture (`onDragStart`).
pub fn route_move(drag: &mut RouteDrag, ctx: &RouteCtx, x: f64, y: f64) -> Option<(RoutePatch, bool)> {
	let ray = ray_from(ctx.view, &ctx.pane, x, y)?;
	if drag.slide {
		let floor = Plane { normal: [0.0, 1.0, 0.0], constant: -drag.base[1] };
		let world = ray.intersect_plane(&floor)?;
		// nearestPathFraction over the floor (x, z as the screen)
		let points = crate::furniture::route_handles::route_points(ctx.path);
		let curve = op::path_curve(&points);
		if curve.length <= 1e-9 {
			return None;
		}
		let mut best: Option<(f64, f64)> = None;
		for i in 1..curve.points.len() {
			let (a, b) = (curve.points[i - 1], curve.points[i]);
			let (dx, dy) = (b.x - a.x, b.z - a.z);
			let len_sq = dx * dx + dy * dy;
			let w = if len_sq < 1e-12 { 0.0 } else { (((world[0] - a.x) * dx + (world[2] - a.z) * dy) / len_sq).clamp(0.0, 1.0) };
			let d = math::hypot(a.x + dx * w - world[0], a.z + dy * w - world[2]);
			if best.map_or(true, |bb| d < bb.0) {
				best = Some((d, (curve.cumulative[i - 1] + (curve.cumulative[i] - curve.cumulative[i - 1]) * w) / curve.length));
			}
		}
		let t = (drag.fractions[drag.index - 1] + PATH_MARK_CLEARANCE).max((drag.fractions[drag.index + 1] - PATH_MARK_CLEARANCE).min(best?.1));
		let first = !drag.recorded;
		drag.recorded = true;
		let marks = drag.marks.iter().enumerate().map(|(i, m)| if i + 1 == drag.index { Mark { t, ..*m } } else { *m }).collect();
		return Some((RoutePatch::Marks(marks), first));
	}
	let world = ray.intersect_plane(&drag.plane)?;
	let delta = match drag.axis {
		Some(dir) => scale(dir, dot(sub(world, drag.hit_start), dir)),
		None => sub(world, drag.hit_start),
	};
	let first = !drag.recorded;
	drag.recorded = true;
	let moved = drag
		.bend
		.start_controls
		.iter()
		.zip(&drag.bend.weights)
		.map(|(c, w)| if !(*w > 0.0) { *c } else { Control { x: c.x + delta[0] * w, y: Some(0f64.max(c.y.unwrap_or(0.0) + delta[1] * w)), z: c.z + delta[2] * w } })
		.collect();
	Some((RoutePatch::Points(moved), first))
}

/// ObjectPathHandles `onDouble`: the marks with one more dot where the pointer is on the route, and its index.
pub fn route_double(ctx: &RouteCtx, x: f64, y: f64) -> Option<(Vec<Mark>, usize)> {
	let fractions = op::path_mark_fractions(ctx.path);
	if fractions.len() >= MAX_PATH_MARKS {
		return None;
	}
	let (d, t) = ctx.nearest_on_screen(x, y)?;
	if d > PATH_LINE_PICK_PX || fractions.iter().any(|f| (f - t).abs() < PATH_MARK_CLEARANCE) {
		return None;
	}
	op::insert_path_mark(ctx.path, t)
}

/// ObjectPathHandles `onKey` (Delete or Backspace with a mark selected): the marks without the selected interior
/// one; None when the key is not the handles' or the mark is an end (the key is still taken then).
pub fn route_delete(ctx: &RouteCtx) -> Option<Vec<Mark>> {
	let sel = ctx.selected?;
	let fractions = op::path_mark_fractions(ctx.path);
	if sel == 0 || sel >= fractions.len() - 1 {
		return None;
	}
	Some(op::path_marks(ctx.path).into_iter().enumerate().filter(|(i, _)| i + 1 != sel).map(|(_, m)| m).collect())
}

/// `{ ...path, ...patch }` as a value.
pub fn route_with(path: &Value, patch: &RoutePatch) -> Value {
	let mut next = path.clone();
	match patch {
		RoutePatch::Points(points) => next.set(
			"points",
			Value::Arr(
				points
					.iter()
					.map(|c| {
						let mut fields = vec![("x", Value::Num(c.x))];
						if let Some(y) = c.y {
							fields.push(("y", Value::Num(y)));
						}
						fields.push(("z", Value::Num(c.z)));
						Value::obj(fields)
					})
					.collect(),
			),
		),
		RoutePatch::Marks(marks) => next.set("marks", marks_value(marks)),
	}
	next
}

pub fn marks_value(marks: &[Mark]) -> Value {
	Value::Arr(marks.iter().map(|m| Value::obj(vec![("t", Value::Num(m.t)), ("bank", Value::Num(m.bank)), ("pitch", Value::Num(m.pitch))])).collect())
}

// ---- crane marks ----

/// What CraneHandles reads: the rail, the crane marks `(t, height)`, the rail's control points, the selection.
pub struct CraneCtx<'a> {
	pub rail: &'a crate::camera::camera_follow::Rail,
	pub marks: &'a [(f64, f64)],
	pub controls: Option<&'a [Control]>,
	pub selected: Option<usize>,
	pub mode: &'a str,
	pub view: &'a CamState,
	pub pane: [f64; 4],
}

impl CraneCtx<'_> {
	fn base(&self, i: usize) -> (f64, f64) {
		crate::camera::camera_follow::rail_point(self.rail, self.marks[i].0 * self.rail.length)
	}
	fn places(&self) -> Vec<Option<V3>> {
		(0..self.marks.len()).map(|i| {
			let b = self.base(i);
			Some([b.0, self.marks[i].1, b.1])
		}).collect()
	}
}

/// A drag CraneHandles holds.
#[derive(Debug, Clone)]
pub enum CraneDrag {
	/// An arrow ("x", "y", "z") or the floor (a free press: rail-dot-drag.js).
	Axis { axis: String, index: usize, dir: V3, plane: Plane, hit_start: V3, start_height: f64, bend: Option<Bend> },
	Free { index: usize, slide: bool },
}

/// What a crane move changes: the marks `(t, height)` or the rail's control points.
#[derive(Debug, Clone)]
pub enum CranePatch {
	Points(Vec<(f64, f64)>),
	Rail(Vec<Control>),
}

/// CraneHandles `onDown`: whether it was taken, the mark selected, the drag.
pub fn crane_down(ctx: &CraneCtx, x: f64, y: f64, shift: bool) -> (bool, Option<usize>, Option<CraneDrag>) {
	let Some(ray) = ray_from(ctx.view, &ctx.pane, x, y) else { return (false, None, None) };
	let meshes = mark_meshes(&ctx.places(), ctx.selected, ctx.mode != "rotate", ctx.view.position, "craneIndex", "craneAxis");
	let hits = intersect(&ray, &meshes, GIZMO_MASK);
	let fractions: Vec<f64> = ctx.marks.iter().map(|m| m.0).collect();
	if let (Some(axis), Some(sel)) = (first_with(&hits, &meshes, "craneAxis:"), ctx.selected.filter(|s| *s < ctx.marks.len())) {
		let (bx, bz) = ctx.base(sel);
		let origin = [bx, ctx.marks[sel].1, bz];
		let dir = CRANE_AXES.iter().find(|(a, _)| *a == axis).map(|(_, d)| *d).unwrap();
		let normal = cross(cross(dir, Eye::of(ctx.view).direction()), dir);
		if dot(normal, normal) < 1e-6 {
			return (false, None, None);
		}
		let plane = Plane::from_normal_and_point(normalize(normal), origin);
		let Some(hit_start) = ray.intersect_plane(&plane) else { return (false, None, None) };
		let bend = if axis == "y" { None } else { ctx.controls.and_then(|c| prepare_rail_bend(c, Control { x: bx, y: None, z: bz }, &fractions, sel, f64::INFINITY)) };
		if axis != "y" && bend.is_none() {
			return (false, None, None);
		}
		return (true, None, Some(CraneDrag::Axis { axis: axis.to_string(), index: sel, dir, plane, hit_start, start_height: ctx.marks[sel].1, bend }));
	}
	let Some(index) = first_with(&hits, &meshes, "craneIndex:").and_then(|i| i.parse::<usize>().ok()) else { return (false, None, None) };
	let drag = match floor_drag_start(ctx.controls, Some(ctx.base(index)), &fractions, index, &ray, shift) {
		Some(f) => CraneDrag::Axis { axis: "floor".into(), index, dir: [0.0; 3], plane: f.plane, hit_start: f.hit_start, start_height: ctx.marks[index].1, bend: Some(f.bend) },
		None => CraneDrag::Free { index, slide: shift },
	};
	(true, Some(index), Some(drag))
}

fn nearest_rail_t(rail: &crate::camera::camera_follow::Rail, x: f64, z: f64) -> f64 {
	let (mut best_i, mut best_d) = (0usize, f64::INFINITY);
	for (i, p) in rail.points.iter().enumerate() {
		let d = math::hypot(p.0 - x, p.1 - z);
		if d < best_d {
			best_d = d;
			best_i = i;
		}
	}
	rail.cum_len[best_i] / rail.length
}

/// CraneHandles `onMove` during a drag.
pub fn crane_move(drag: &CraneDrag, ctx: &CraneCtx, x: f64, y: f64) -> Option<CranePatch> {
	let ray = ray_from(ctx.view, &ctx.pane, x, y)?;
	let points = ctx.marks;
	match drag {
		CraneDrag::Axis { axis, index, dir, plane, hit_start, start_height, bend } => {
			points.get(*index)?;
			let world = ray.intersect_plane(plane)?;
			// `world.sub(hitStart)` changes `world` itself: the floor drag reads the offset
			let world = sub(world, *hit_start);
			let travel = dot(world, *dir);
			if axis == "y" {
				let height = 0.1f64.max(12f64.min(start_height + travel));
				return Some(CranePatch::Points(points.iter().enumerate().map(|(i, m)| if i == *index { (m.0, height) } else { *m }).collect()));
			}
			let bend = bend.as_ref()?;
			let dx = if axis == "x" { travel } else if axis == "floor" { world[0] } else { 0.0 };
			let dz = if axis == "z" { travel } else if axis == "floor" { world[2] } else { 0.0 };
			Some(CranePatch::Rail(bend.start_controls.iter().zip(&bend.weights).map(|(c, w)| if *w > 0.0 { Control { x: c.x + dx * w, z: c.z + dz * w, ..*c } } else { *c }).collect()))
		}
		CraneDrag::Free { index, slide } => {
			let point = *points.get(*index)?;
			if *slide && *index > 0 && *index < points.len() - 1 {
				let plane = Plane { normal: [0.0, 1.0, 0.0], constant: -point.1 };
				let world = ray.intersect_plane(&plane)?;
				let t = (points[index - 1].0 + 0.02).max((points[index + 1].0 - 0.02).min(nearest_rail_t(ctx.rail, world[0], world[2])));
				return Some(CranePatch::Points(points.iter().enumerate().map(|(i, m)| if i == *index { (t, m.1) } else { *m }).collect()));
			}
			let base = ctx.base(*index);
			let mut facing = Eye::of(ctx.view).direction();
			facing[1] = 0.0;
			if dot(facing, facing) < 1e-6 {
				return None;
			}
			let plane = Plane::from_normal_and_point(normalize(facing), [base.0, 0.0, base.1]);
			let world = ray.intersect_plane(&plane)?;
			let height = 0.1f64.max(12f64.min(world[1]));
			let mut t = point.0;
			if *index > 0 && *index < points.len() - 1 {
				t = (points[index - 1].0 + 0.02).max((points[index + 1].0 - 0.02).min(nearest_rail_t(ctx.rail, world[0], world[2])));
			}
			Some(CranePatch::Points(points.iter().enumerate().map(|(i, m)| if i == *index { (t, height) } else { *m }).collect()))
		}
	}
}

/// A crane mark CraneHandles `onDouble` adds: its `t`, its height on the curve, the turn the marks give there
/// (`railTurnAt`, None when no mark turns) and its index once the marks are sorted by `t`.
#[derive(Debug, Clone, PartialEq)]
pub struct CraneAdd {
	pub t: f64,
	pub height: f64,
	pub turn: Option<(f64, f64)>,
	pub index: usize,
}

/// CraneHandles `onDouble`: the mark a double-click near a rail point adds, None when the click is not the handles'
/// (farther than 14 px from every rail point, eight marks already, or within 0.03 of a mark). `turns` are the marks'
/// `(t, yawDeg, pitchDeg)` as stored (0 where absent).
pub fn crane_double(ctx: &CraneCtx, turns: &[(f64, f64, f64)], x: f64, y: f64) -> Option<CraneAdd> {
	let height_at = |t: f64| crate::camera::camera_follow::crane_height_at(Some(ctx.marks), t);
	let mut best: Option<(f64, f64)> = None;
	for (i, p) in ctx.rail.points.iter().enumerate() {
		let t = ctx.rail.cum_len[i] / ctx.rail.length;
		let Some(screen) = pane_project(ctx.view, &ctx.pane, [p.0, height_at(t), p.1]) else { continue };
		let d = math::hypot(screen.0 - x, screen.1 - y);
		if best.map_or(true, |b| d < b.0) {
			best = Some((d, t));
		}
	}
	let (d, t) = best?;
	if d > 14.0 || ctx.marks.len() >= 8 || ctx.marks.iter().any(|m| (m.0 - t).abs() < 0.03) {
		return None;
	}
	let turn = crate::camera::camera_rail_head::rail_turn_at(turns, t);
	// `[...points, added].sort((a, b) => a.t - b.t)`: a stable sort, the new mark after any of equal `t`
	let index = ctx.marks.iter().filter(|m| m.0 <= t).count();
	Some(CraneAdd { t, height: height_at(t), turn, index })
}

/// CraneHandles `onKey` (Delete or Backspace): the index of the selected interior mark to remove, None when no
/// interior mark is selected (the key then goes on).
pub fn crane_delete(ctx: &CraneCtx) -> Option<usize> {
	let index = ctx.selected?;
	(index > 0 && index < ctx.marks.len().saturating_sub(1)).then_some(index)
}
