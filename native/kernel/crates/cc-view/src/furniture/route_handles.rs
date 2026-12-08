//! Furniture slot `route_handles` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: stage-editor-gizmos.jsx `ObjectPathHandles` with route-owner.js (`pathIndex`, `pathRing`): the
//! selected object's route (or its nearest routed descendant's) in the editor view, on GIZMO_LAYER: the travel curve
//! as a drei line, a dot and an invisible grab halo per mark (the ends and the authored marks), a lean bar on a
//! mark that leans the body, and on the selected mark the move arrows (or, under the rotate tool on an interior
//! mark, the bank and pitch rings). App.jsx mounts it with `enabled={!preview && !lookThroughShot && !ikMode &&
//! !posing && !!routeOwner?.path}`. Hover and drag state (`hover`, `lineHover`, `ringHover`, `dragInfo`) are the
//! pointer's: a still session has none.
use super::shot_ghost::stage_ctx::StageCtx;
use super::shot_ghost::stage_graph::*;
use super::{Ctx, Furniture};
use crate::page::session::Studio;
use crate::scene::object_path::{self as op, ObjectPath, P3};
use crate::scene::three_geometry as tg;
use crate::scene::three_object::{self as t, Graph, Node, Order, V3};
use cc_doc::json::Value;
use cc_doc::math;

/// stage-editor-gizmos.jsx constants shared by the route and crane handles.
pub const CRANE_ARROW_LEN: f64 = 0.5;
pub const CRANE_GIZMO_SCALE: f64 = 0.16;
pub const CRANE_AXES: [(&str, V3, &str); 3] = [("x", [1.0, 0.0, 0.0], "#ff5340"), ("y", [0.0, 1.0, 0.0], "#54e05c"), ("z", [0.0, 0.0, 1.0], "#3d8bff")];
const PATH_RING_R: f64 = 0.42;
const PATH_RINGS: [(&str, &str, V3); 2] = [("bank", "#ffb454", [0.0, 0.0, 0.0]), ("pitch", "#7cc7ff", [0.0, math::PI / 2.0, 0.0])];

/// What the pointer does over the handles (all none in a still session).
#[derive(Debug, Clone, Default)]
pub struct Pointer {
	pub hover: Option<usize>,
	pub line_hover: bool,
	pub ring_hover: Option<String>,
	/// `dragInfo`: `{ ring }`, `{ slide }` or `{ t0, radius }`.
	pub drag_ring: Option<String>,
	pub drag_slide: bool,
	pub drag_span: Option<(f64, f64)>,
}

/// object-path.js `asPoint` over a stored route's points.
pub fn route_points(path: &Value) -> Vec<P3> {
	let fin = |p: &Value, k: &str| p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
	path.get("points").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|p| P3 { x: fin(p, "x"), y: fin(p, "y"), z: fin(p, "z") }).collect()
}

/// The route as `pathPointAtFraction` reads it (its points only).
pub fn as_path(path: &Value) -> ObjectPath {
	ObjectPath { points: route_points(path), marks: op::path_marks(path), timing: None, speed: 1.0, face_travel: false, r#loop: false, extend: false }
}

fn yaw_at(path: &ObjectPath, t: f64) -> f64 {
	let before = op::path_point_at_fraction(path, 0f64.max(t - 0.01));
	let after = op::path_point_at_fraction(path, 1f64.min(t + 0.01));
	match (before, after) {
		(Some(b), Some(a)) => math::atan2(a.x - b.x, a.z - b.z),
		_ => 0.0,
	}
}

/// The move arrows on a selected mark (the crane's grammar): per axis a shaft, a head and an invisible grab
/// cylinder marked `mark_key` (`pathAxis` / `craneAxis`).
pub fn axis_arrows(st: &mut Stage, gizmo: usize, mark_key: &str) {
	for (axis, dir, color) in CRANE_AXES {
		let g = st.add(gizmo, with_quat(Node::group(), quat_up_to(dir)));
		let emissive = |c: &str| mat("MeshStandardMaterial", vec![("color", s("#000000")), ("emissive", s(c)), ("emissiveIntensity", n(2.2)), ("toneMapped", b(false)), ("depthTest", b(false)), ("depthWrite", b(false)), ("transparent", b(true)), ("opacity", n(0.95))]);
		let shaft = st.mesh(g, tg::cylinder_geometry(0.016, 0.016, CRANE_ARROW_LEN, 8, "CylinderGeometry"), emissive(color));
		st.add(g, order(shaft.at([0.0, CRANE_ARROW_LEN / 2.0 + 0.08, 0.0]), 999));
		let head = st.mesh(g, tg::cone_geometry(0.05, 0.14, 14), emissive(color));
		st.add(g, order(head.at([0.0, CRANE_ARROW_LEN + 0.08 + 0.07, 0.0]), 999));
		let grab = st.mesh(g, tg::cylinder_geometry(0.09, 0.09, CRANE_ARROW_LEN + 0.14, 8, "CylinderGeometry"), hidden());
		st.add(g, grab.at([0.0, (CRANE_ARROW_LEN + 0.14) / 2.0 + 0.08, 0.0]).mark(mark_key, s(axis)));
	}
}

/// The gizmo's constant on-screen size (`useFrame`): `max(0.35, distance from the camera x 0.16)`.
pub fn gizmo_scale(eye: V3, at: V3) -> f64 {
	0.35f64.max(t::length(t::sub(eye, at)) * CRANE_GIZMO_SCALE)
}

/// The component's nodes. `eye`: the editor camera's world position (the gizmo's size).
pub fn handles(path: Option<&Value>, selected_index: Option<usize>, enabled: bool, mode: &str, eye: V3, p: &Pointer) -> Stage {
	let mut st = Stage::new();
	let Some(path) = path.filter(|_| enabled) else { return st };
	let points = route_points(path);
	if points.len() < 2 {
		return st;
	}
	let route = as_path(path);
	let curve = op::path_curve(&points);
	let line_points: Vec<V3> = curve.points.iter().map(|q| [q.x, q.y + 0.02, q.z]).collect();
	if line_points.len() < 2 {
		return st;
	}
	let fractions = op::path_mark_fractions(path);
	let marks: Vec<Option<P3>> = fractions.iter().map(|t| op::path_point_at_fraction(&route, *t)).collect();
	let mark_rows = op::path_marks(path);
	let root = st.add(Graph::ROOT, Node::group());
	let line = st.line2(&line_points, mat("LineMaterial", vec![("color", s(if p.line_hover { "#d4f7e2" } else { "#6fcf97" })), ("linewidth", n(if p.line_hover { 4.0 } else { 2.5 })), ("transparent", b(true)), ("opacity", n(if p.line_hover { 1.0 } else { 0.9 }))]));
	st.add(root, line);
	let selected = selected_index.and_then(|i| marks.get(i).copied().flatten());
	if let (Some(sel), Some(si)) = (selected, selected_index) {
		let at = [sel.x, sel.y, sel.z];
		let gizmo = st.add(root, order(scaled(Node::group().at(at), gizmo_scale(eye, at)), 999));
		let lean_frame = (si > 0 && si < fractions.len() - 1).then(|| yaw_at(&route, fractions[si]));
		if mode == "rotate" {
			if let Some(yaw) = lean_frame {
				let frame = st.add(gizmo, with_quat(Node::group(), t::q_from_euler([0.0, yaw, 0.0], Order::Xyz)));
				for (key, color, rotation) in PATH_RINGS {
					let lit = p.drag_ring.as_deref() == Some(key) || (p.drag_ring.is_none() && !p.drag_slide && p.drag_span.is_none() && p.ring_hover.as_deref() == Some(key));
					let g = st.add(frame, Node::group().rot(rotation));
					let ring = st.mesh(g, torus_geometry(PATH_RING_R, 0.022, 8, 48), mat("MeshStandardMaterial", vec![("color", s("#000000")), ("emissive", s(if lit { "#ffd23d" } else { color })), ("emissiveIntensity", n(if lit { 3.0 } else { 2.2 })), ("toneMapped", b(false)), ("depthTest", b(false)), ("depthWrite", b(false)), ("transparent", b(true)), ("opacity", n(0.95))]));
					st.add(g, order(ring, 999));
					let band = st.mesh(g, torus_geometry(PATH_RING_R, 0.07, 6, 32), hidden());
					st.add(g, band.mark("pathRing", s(key)));
				}
			}
		} else {
			axis_arrows(&mut st, gizmo, "pathAxis");
		}
	}
	for (index, point) in marks.iter().enumerate() {
		let Some(point) = point else { continue };
		let g = st.add(root, Node::group().at([point.x, point.y, point.z]));
		let hovered = p.hover == Some(index);
		let color = if Some(index) == selected_index {
			if hovered { "#ffd08a" } else { "#ffb454" }
		} else if hovered {
			"#d4f7e2"
		} else {
			"#6fcf97"
		};
		let dot = st.mesh(g, tg::sphere_geometry(0.085, 16, 12), mat("MeshBasicMaterial", vec![("color", s(color)), ("depthTest", b(false)), ("transparent", b(true)), ("opacity", n(0.95))]));
		st.add(g, order(scaled(dot.mark("pathIndex", n(index as f64)), if hovered { 1.3 } else { 1.0 }), 998));
		// the lean bar of a mark that leans the body (marks are the interior dots: index i + 1)
		if index >= 1 {
			if let Some(m) = mark_rows.get(index - 1).filter(|m| m.bank != 0.0 || m.pitch != 0.0) {
				let yaw = yaw_at(&route, m.t);
				let q = t::q_from_euler([-m.pitch * (math::PI / 180.0), yaw, m.bank * (math::PI / 180.0)], Order::Yxz);
				let lean = st.add(g, with_quat(Node::group(), q));
				let across = st.mesh(lean, tg::box_geometry(0.7, 0.03, 0.03), mat("MeshBasicMaterial", vec![("color", s("#ffb454")), ("depthTest", b(false)), ("transparent", b(true)), ("opacity", n(0.95))]));
				st.add(lean, order(across, 998));
				let along = st.mesh(lean, tg::box_geometry(0.03, 0.03, 0.46), mat("MeshBasicMaterial", vec![("color", s("#ffd08a")), ("depthTest", b(false)), ("transparent", b(true)), ("opacity", n(0.95))]));
				st.add(lean, order(along, 998));
			}
		}
		let halo = st.mesh(g, tg::sphere_geometry(0.24, 10, 8), hidden());
		st.add(g, halo.mark("pathIndex", n(index as f64)));
	}
	// the span a bend drag deforms, lit on the route (a drag only)
	if let (Some((t0, radius)), true) = (p.drag_span, selected.is_some()) {
		let span: Vec<V3> = (0..curve.points.len())
			.filter(|&i| {
				let t = curve.cumulative[i] / curve.length;
				t >= t0 - radius && t <= t0 + radius
			})
			.map(|i| [curve.points[i].x, curve.points[i].y + 0.03, curve.points[i].z])
			.collect();
		if span.len() >= 2 {
			let lit = st.line2(&span, mat("LineMaterial", vec![("color", s("#ffb454")), ("linewidth", n(4.0)), ("transparent", b(true)), ("opacity", n(0.9))]));
			st.add(root, lit);
		}
	}
	st.set_layers(GIZMO_MASK);
	st
}

pub fn stage(studio: &Studio) -> Stage {
	let sc = StageCtx::of(studio);
	let enabled = !sc.preview && !sc.look_through && sc.route.is_some();
	handles(sc.route.as_ref(), sc.path_point_index.map(|i| i as usize), enabled, &sc.mode, studio.eye.cam.position, &Pointer::default())
}

pub fn draw(ctx: &Ctx) -> Furniture {
	stage(ctx.studio).finish().0
}
