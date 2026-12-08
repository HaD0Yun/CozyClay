//! Furniture slot `rail_handles` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: stage-editor-gizmos.jsx `CameraRailScenePreview` (the active shot's drawn rail in the editor
//! view: its floor line, and on a craned rail the lifted line the lens rides) and `ShotPathPreview` (the
//! waypoints mode's path from the active character through the waypoints, a ring and a number per waypoint), both on
//! GIZMO_LAYER. App.jsx mounts the rail with `!preview && railCurve` and the path with `waypointMode && !preview`.
//! A free drag of a crane dot bends the rail (rail-dot-drag.js): handles/rail_dot_drag.rs.
use super::crane_marks::{join, CraneMark};
use super::shot_ghost::stage_ctx::StageCtx;
use super::shot_ghost::stage_graph::*;
use super::{Ctx, Furniture};
use crate::page::session::Studio;
use crate::camera::camera_follow::{crane_height_at, Rail};
use crate::scene::three_geometry as tg;
use crate::scene::three_object::{Graph, Node, V3};
use cc_doc::json::Value;
use cc_doc::math;

/// `CameraRailScenePreview`.
pub fn rail_preview(rail: Option<&Rail>, crane: Option<&[CraneMark]>) -> Stage {
	let mut st = Stage::new();
	let Some(rail) = rail.filter(|r| r.points.len() >= 2) else { return st };
	let floor: Vec<V3> = rail.points.iter().map(|p| [p.0, 0.03, p.1]).collect();
	let heights: Option<Vec<(f64, f64)>> = crane.map(|c| c.iter().map(|m| (m.0, m.1)).collect());
	let lifted: Option<Vec<V3>> = match (&heights, rail.length > 1e-9) {
		(Some(h), true) => Some(rail.points.iter().enumerate().map(|(i, p)| [p.0, crane_height_at(Some(h.as_slice()), rail.cum_len[i] / rail.length), p.1]).collect()),
		_ => None,
	};
	let root = st.add(Graph::ROOT, Node::group());
	let fl = st.line2(&floor, mat("LineMaterial", vec![("color", s("#a78bfa")), ("linewidth", n(2.0)), ("transparent", b(true)), ("opacity", n(if lifted.is_some() { 0.35 } else { 0.8 })), ("depthWrite", b(false))]));
	st.add(root, fl);
	if let Some(lifted) = lifted {
		let li = st.line2(&lifted, mat("LineMaterial", vec![("color", s("#a78bfa")), ("linewidth", n(2.5)), ("transparent", b(true)), ("opacity", n(0.9)), ("depthWrite", b(false))]));
		st.add(root, li);
	}
	st.set_layers(GIZMO_MASK);
	st
}

/// `ShotPathPreview`: `waypoints` `[{ id, x, z }]`, `start` the active character's ground point. The waypoint
/// numbers are drei `<Text>` (troika glyph meshes): drawn as screen text overlays by the device, not recorded as
/// meshes here (listed in the lane's handoff).
pub fn shot_path_preview(waypoints: &[Value], start: (f64, f64), active: Option<&str>) -> Stage {
	let mut st = Stage::new();
	if waypoints.is_empty() {
		return st;
	}
	let num = |w: &Value, k: &str| w.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	let root = st.add(Graph::ROOT, Node::group());
	let mut positions = vec![start.0, 0.03, start.1];
	for w in waypoints {
		positions.extend_from_slice(&[num(w, "x"), 0.03, num(w, "z")]);
	}
	let gid = st.g.geometry(tg::buffer_geometry(&positions, None));
	st.add(root, Node::item("Line", gid, vec![mat("LineBasicMaterial", vec![("color", s("#4e9fb3")), ("transparent", b(true)), ("opacity", n(0.8)), ("depthWrite", b(false))])]));
	for w in waypoints {
		let on = w.get("id").and_then(Value::as_str).is_some_and(|id| Some(id) == active);
		let g = st.add(root, Node::group().at([num(w, "x"), 0.03, num(w, "z")]));
		let ring = st.mesh(g, tg::ring_geometry(0.21, 0.25, 32, 1), mat("MeshBasicMaterial", vec![("color", s(if on { "#ffd76c" } else { "#4e9fb3" })), ("depthWrite", b(false))]));
		st.add(g, ring.rot([-math::PI / 2.0, 0.0, 0.0]));
	}
	st.set_layers(GIZMO_MASK);
	st
}

pub fn stages(studio: &Studio) -> Vec<Stage> {
	let sc = StageCtx::of(studio);
	let mut out = Vec::new();
	if !sc.preview {
		out.push(rail_preview(sc.rail.as_ref(), sc.camera.crane_height.as_deref()));
	}
	// waypointMode is the timeline's toggle (the page's): a session does not hold it yet
	out
}

pub fn draw(ctx: &Ctx) -> Furniture {
	join(stages(ctx.studio).iter().map(|s| s.finish().0).collect())
}
