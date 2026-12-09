//! Furniture slot `plan_board` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: planview.jsx `PlanBoard` (985 lines) with plan-cast-ring.jsx `CastRing`: the Top-View board on
//! PLAN_LAYER (only the plan camera draws it): the shot camera's puck with its lens wedge, each cast member's ring,
//! dot and facing handle, each shown object's footprint (a selected one in amber with a turn handle, an Empty or a
//! light as a cross and ring), the waypoints path, the subject's movement guide while a rail is shown, the active
//! shot's rail with its start and end marks, the selected object's route with its marks, and the key light. Labels
//! are drei `<Text>`: drawn as lettering (stage_graph.rs `text`).
//!
//! What the board shows of the page's state that a session does not hold yet (the timeline's rail-draw, path-draw
//! and waypoints toggles, the live rail stroke, a drag on a puck, the hover on a route mark, the landing page's
//! minimal board, auto colour) is read as off. The plan pane is shown by the plan navigation (bind-playback): until
//! a session shows it, `draw` draws nothing (the editor and shot cameras do not see PLAN_LAYER); `stages` is the
//! board as the plan camera would draw it.
use super::route_handles::{as_path, route_points};
use super::shot_ghost::stage_ctx::StageCtx;
use super::shot_ghost::stage_graph::*;
use super::{Ctx, Furniture};
use crate::page::session::Studio;
use crate::scene::js;
use crate::scene::object_path as op;
use crate::scene::three_geometry as tg;
use crate::scene::three_object::{self as t, Graph, Mat, Node, V3};
use cc_doc::json::Value;
use cc_doc::math;

const PUCK_R: f64 = 0.34;
const HANDLE_DIST: f64 = 1.25;
const HANDLE_R: f64 = 0.14;
const CAMERA_COLOR: &str = "#007f9e";
const SUBJECT_ONE_COLOR: &str = "#2457d6";
const SUBJECT_TWO_COLOR: &str = "#d63b55";
const OBJECT_COLOR: &str = "#f3f0ea";
const PROP_EDGE_COLOR: &str = "#a19b91";
const PROP_LABEL_COLOR: &str = "#8a847b";
const SELECTED_COLOR: &str = "#b77900";
const CAST_RING_INNER: f64 = 0.62;
const CAST_RING_OUTER: f64 = 0.8;
const WAYPOINT_COLOR: &str = "#078267";
const RAIL_COLOR: &str = "#7137c8";
const SUBJECT_PATH_COLOR: &str = "#008f83";
const OBJECT_PATH_COLOR: &str = "#6fcf97";
const OBJECT_PATH_SELECTED_COLOR: &str = "#ffb454";
const OBJECT_PATH_LIT_COLOR: &str = "#d4f7e2";
/// scene-objects.js EMPTY_MARKER_SIZE.
const EMPTY_MARKER_SIZE: f64 = 0.3;
const FLAT: V3 = [-math::PI / 2.0, 0.0, 0.0];

/// A drag on a board entity (`{ id, mode }`): none in a still session.
#[derive(Debug, Clone, Default)]
pub struct BoardPointer {
	pub drag: Option<(String, String)>,
	pub hover_mark: Option<usize>,
	pub hover_line: bool,
	pub rail_stroke: Option<Vec<(f64, f64)>>,
}

impl BoardPointer {
	fn state(&self, id: &str) -> (bool, bool) {
		match &self.drag {
			Some((d, mode)) if d == id => (mode == "move", mode == "turn"),
			_ => (false, false),
		}
	}
}

/// What the board is drawn from (App.jsx's PlanBoard props).
#[derive(Debug, Clone, Default)]
pub struct BoardProps {
	/// The shot camera's floor place and `look.yaw`.
	pub cam: Option<(f64, f64, f64)>,
	pub fov_deg: f64,
	/// The cast rows, proxy figures placed at the frame (`characterPlacements`).
	pub characters: Vec<Value>,
	/// `stageSceneObjects`: the objects as drawn at the frame, the effectively hidden left out.
	pub objects: Vec<Value>,
	pub selected_object_id: Option<String>,
	pub waypoints: Vec<Value>,
	pub path_start: (f64, f64),
	pub active_waypoint_id: Option<String>,
	pub rail_draw: bool,
	pub rail_points: Option<Vec<(f64, f64)>>,
	pub subject_track: Option<Vec<(f64, f64)>>,
	pub object_path: Option<Value>,
	pub object_path_selected: Option<usize>,
	pub key_light: Option<(f64, f64)>,
	pub minimal: bool,
	/// plan-cast-ring.jsx CastDot's scale: one world unit per board pixel when the board has a height, else 1.
	pub dot_scale: f64,
}

fn basic(color: &str, extra: Vec<(&str, Value)>) -> Mat {
	let mut props = vec![("color", s(color))];
	props.extend(extra);
	mat("MeshBasicMaterial", props)
}
fn overlay(color: &str, opacity: Option<f64>) -> Mat {
	let mut extra = vec![("depthWrite", b(false)), ("depthTest", b(false))];
	if let Some(o) = opacity {
		extra.insert(0, ("opacity", n(o)));
		extra.insert(0, ("transparent", b(true)));
	}
	basic(color, extra)
}

/// planview.jsx `PlanLabel`.
fn plan_label(st: &mut Stage, parent: usize, text: &str, color: &'static str, offset: f64, muted: bool) {
	let node = st.text(TextSpec { text: text.into(), font_size: if muted { 0.26 } else { 0.32 }, color, outline: !muted });
	st.add(parent, order(node.at([0.0, 0.05, offset]).rot(FLAT), if muted { 8 } else { 12 }));
}

/// planview.jsx `Puck`.
fn puck(st: &mut Stage, parent: usize, color: &'static str, dragging: bool, turning: bool, show_body: bool, handle_dist: f64) {
	let g = st.add(parent, Node::group());
	if show_body {
		let body = st.mesh(g, circle_from(PUCK_R, 6, math::PI / 6.0), overlay(color, Some(0.94)));
		st.add(g, order(body.at([0.0, 0.03, 0.0]).rot(FLAT), 10));
		let ring = st.mesh(g, ring_from(PUCK_R * if dragging { 1.24 } else { 1.14 }, PUCK_R * if dragging { 1.45 } else { 1.32 }, 6, 1, math::PI / 6.0), overlay(color, Some(if dragging { 0.9 } else { 0.46 })));
		st.add(g, order(ring.at([0.0, 0.04, 0.0]).rot(FLAT), 10));
	}
	let stem = st.mesh(g, tg::plane_geometry(0.07, handle_dist), overlay(color, Some(if turning { 1.0 } else { 0.68 })));
	st.add(g, order(stem.at([0.0, 0.035, handle_dist / 2.0]).rot(FLAT), 9));
	let knob = st.mesh(g, circle_from(if turning { HANDLE_R * 1.2 } else { HANDLE_R }, 4, math::PI / 4.0), overlay(color, None));
	st.add(g, order(knob.at([0.0, 0.045, handle_dist]).rot(FLAT), 11));
	let rim = st.mesh(g, ring_from(HANDLE_R * 1.42, HANDLE_R * 1.62, 4, 1, math::PI / 4.0), overlay(color, Some(if turning { 1.0 } else { 0.72 })));
	st.add(g, order(rim.at([0.0, 0.044, handle_dist]).rot(FLAT), 11));
}

/// planview.jsx `FrustumWedge`.
fn frustum_wedge(st: &mut Stage, parent: usize, fov_deg: f64, active: bool) {
	let half = (fov_deg * math::PI) / 180.0 / 2.0;
	let spread = math::atan(math::tan(half) * (16.0 / 9.0));
	let reach = 6.0;
	let points = [0.0, 0.0, 0.0, -math::sin(spread) * reach, 0.0, -math::cos(spread) * reach, math::sin(spread) * reach, 0.0, -math::cos(spread) * reach];
	let g = tg::buffer_geometry(&points, None).compute_vertex_normals();
	let wedge = st.mesh(parent, g, overlay(CAMERA_COLOR, Some(if active { 0.46 } else { 0.28 })).with_side());
	st.add(parent, order(wedge.at([0.0, 0.02, 0.0]), 8));
}

trait Side2 {
	fn with_side(self) -> Mat;
}
impl Side2 for Mat {
	fn with_side(mut self) -> Mat {
		self.params.push(("side".into(), n(2.0)));
		self
	}
}

/// plan-cast-ring.jsx `CastRing` (the ring at its real size, the dot at a constant size on screen).
fn cast_ring(st: &mut Stage, parent: usize, color: &'static str, dot_scale: f64) {
	let ring = st.mesh(parent, tg::ring_geometry(CAST_RING_INNER, CAST_RING_OUTER, 40, 1), overlay(color, Some(0.9)));
	st.add(parent, order(ring.at([0.0, 0.05, 0.0]).rot(FLAT), 11));
	let dot = st.add(parent, scaled(Node::group().at([0.0, 0.07, 0.0]), dot_scale));
	for (radius, white, opacity, ord) in [(18.0, false, 0.22, 13), (11.0, true, 1.0, 14), (8.0, false, 1.0, 15)] {
		let disc = st.mesh(dot, tg::circle_geometry(radius, 32), overlay(if white { "#ffffff" } else { color }, Some(opacity)));
		st.add(dot, order(disc.rot(FLAT), ord));
	}
}

/// object-catalog.jsx `displayObjectLabel(name)` for a label: the name as stored (the catalogue's display names
/// are the page's; a label is drawn, never read by a model), cut to eight characters.
fn label_of(object: &Value) -> String {
	object.get("name").and_then(Value::as_str).unwrap_or("").chars().take(8).collect()
}

fn is_empty_object(o: &Value) -> bool {
	matches!(o.get("renderer").and_then(Value::as_str), Some("empty") | Some("light"))
}
fn num(o: &Value, k: &str) -> f64 {
	o.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// planview.jsx `EmptyPlanMarker`.
fn empty_marker(st: &mut Stage, parent: usize, object: &Value, selected: bool, dragging: bool, turning: bool) {
	let half = EMPTY_MARKER_SIZE / 2.0;
	let color = if selected { SELECTED_COLOR } else { PROP_LABEL_COLOR };
	let rotation = (num(object, "rot") * math::PI) / 180.0;
	let g = st.add(parent, Node::group().at([num(object, "x"), 0.0, num(object, "z")]).rot([0.0, rotation, 0.0]));
	for points in [[[-half, 0.04, 0.0], [half, 0.04, 0.0]], [[0.0, 0.04, -half], [0.0, 0.04, half]]] {
		let line = st.line2(&points, mat("LineMaterial", vec![("color", s(color)), ("linewidth", n(if selected { 2.0 } else { 1.5 })), ("transparent", b(true)), ("opacity", n(if selected { 1.0 } else { 0.85 })), ("depthWrite", b(false)), ("depthTest", b(false))]));
		st.add(g, order(line, 12));
	}
	let ring = st.mesh(g, tg::ring_geometry(half * 0.8, half * 0.95, 24, 1), overlay(color, Some(if selected { 0.9 } else { 0.6 })));
	st.add(g, order(ring.at([0.0, 0.036, 0.0]).rot(FLAT), 11));
	let lg = st.add(g, Node::group().at([0.0, 0.0, half + 0.35]).rot([0.0, -rotation, 0.0]));
	plan_label(st, lg, &label_of(object), color, 0.0, !selected);
	if selected {
		puck(st, g, SELECTED_COLOR, dragging, turning, false, half + 0.65);
	}
}

/// planview.jsx `SceneObjectFootprint`.
fn footprint(st: &mut Stage, parent: usize, object: &Value, selected: bool, dragging: bool, turning: bool) {
	if is_empty_object(object) {
		return empty_marker(st, parent, object, selected, dragging, turning);
	}
	let [width, height, depth] = js::object_size(object);
	let handle_dist = depth / 2.0 + 0.65;
	let rotation = (num(object, "rot") * math::PI) / 180.0;
	let y = object.get("y").and_then(Value::as_f64).unwrap_or(0.0);
	let cap_y = y + height + 0.02;
	let g = st.add(parent, Node::group().at([num(object, "x"), 0.0, num(object, "z")]).rot([0.0, rotation, 0.0]));
	if selected {
		let plate = st.mesh(g, tg::plane_geometry(width, depth), overlay(SELECTED_COLOR, Some(0.58)));
		st.add(g, order(plate.at([0.0, 0.032, 0.0]).rot(FLAT), 10));
		let cage = st.mesh(g, tg::box_geometry(width, 0.02, depth), basic(SELECTED_COLOR, vec![("wireframe", b(true)), ("depthTest", b(false))]));
		st.add(g, order(cage.at([0.0, 0.04, 0.0]), 11));
	} else {
		let auto = object.get("autoColor").and_then(Value::as_str).map(str::to_string);
		let cap = st.mesh(g, tg::plane_geometry(width, depth), mat("MeshBasicMaterial", vec![("color", Value::str(auto.unwrap_or_else(|| OBJECT_COLOR.into()))), ("transparent", b(true)), ("opacity", n(0.72)), ("depthWrite", b(false))]));
		st.add(g, order(cap.at([0.0, cap_y, 0.0]).rot(FLAT), 6));
		let (x, z) = (width / 2.0, depth / 2.0);
		let edge = [[-x, cap_y, -z], [x, cap_y, -z], [x, cap_y, z], [-x, cap_y, z], [-x, cap_y, -z]];
		let line = st.line2(&edge, mat("LineMaterial", vec![("color", s(PROP_EDGE_COLOR)), ("linewidth", n(1.0)), ("transparent", b(true)), ("opacity", n(0.7)), ("depthWrite", b(false))]));
		st.add(g, order(line, 7));
	}
	let lg = st.add(g, Node::group().at([0.0, 0.0, depth / 2.0 + 0.45]).rot([0.0, -rotation, 0.0]));
	plan_label(st, lg, &label_of(object), if selected { SELECTED_COLOR } else { PROP_LABEL_COLOR }, 0.0, !selected);
	if selected {
		puck(st, g, SELECTED_COLOR, dragging, turning, false, handle_dist);
	}
}

/// planview.jsx `directionTriangle(from, to, distance)`.
fn direction_triangle(from: (f64, f64), to: (f64, f64), distance: f64) -> Option<tg::Geometry> {
	let (dx, dz) = (to.0 - from.0, to.1 - from.1);
	let length = math::hypot(dx, dz);
	if length < 0.03 {
		return None;
	}
	let (ux, uz) = (dx / length, dz / length);
	let (px, pz) = (-uz, ux);
	let base = (to.0 - ux * distance, to.1 - uz * distance);
	let width = distance * 0.55;
	Some(tg::buffer_geometry(&[to.0, 0.052, to.1, base.0 + px * width, 0.052, base.1 + pz * width, base.0 - px * width, 0.052, base.1 - pz * width], None))
}

/// planview.jsx `SubjectMovementGuide`.
fn movement_guide(st: &mut Stage, parent: usize, track: &[(f64, f64)]) {
	let (Some(&start), Some(&end)) = (track.first(), track.last()) else { return };
	let moving = math::hypot(end.0 - start.0, end.1 - start.1) > 0.05;
	let g = st.add(parent, Node::group());
	let line = st.line2(&[[start.0, 0.041, start.1], [end.0, 0.041, end.1]], mat("LineMaterial", vec![("color", s(SUBJECT_PATH_COLOR)), ("linewidth", n(3.0)), ("transparent", b(true)), ("opacity", n(if moving { 0.95 } else { 0.55 })), ("depthWrite", b(false)), ("depthTest", b(false))]));
	st.add(g, order(line, 9));
	if moving {
		if let Some(arrow) = direction_triangle(start, end, 0.34) {
			let m = st.mesh(g, arrow, overlay(SUBJECT_PATH_COLOR, None).with_side());
			st.add(g, order(m, 11));
		}
	}
	for (point, label) in [(start, "PATH START"), (end, "PATH END")] {
		let pg = st.add(g, Node::group().at([point.0, 0.0, point.1]));
		let ring = st.mesh(pg, tg::ring_geometry(0.12, 0.18, 18, 1), overlay(SUBJECT_PATH_COLOR, None));
		st.add(pg, order(ring.at([0.0, 0.055, 0.0]).rot(FLAT), 11));
		let text = st.text(TextSpec { text: format!("{label} ({}, {})", fixed1(point.0), fixed1(point.1)), font_size: 0.2, color: SUBJECT_PATH_COLOR, outline: true });
		st.add(pg, order(text.at([0.0, 0.06, 0.38]).rot(FLAT), 12));
	}
	if !moving {
		let text = st.text(TextSpec { text: "PLAYER STILL".into(), font_size: 0.24, color: SUBJECT_PATH_COLOR, outline: true });
		st.add(g, order(text.at([start.0, 0.06, start.1 - 0.42]).rot(FLAT), 12));
	}
}

fn fixed1(v: f64) -> String {
	format!("{:.1}", v)
}

/// planview.jsx `CameraRailLine` (`live`: the stroke being drawn).
fn rail_line(st: &mut Stage, parent: usize, points: &[(f64, f64)], live: bool, color: &'static str) {
	if points.len() < 2 {
		return;
	}
	let g = st.add(parent, Node::group());
	let pts: Vec<V3> = points.iter().map(|p| [p.0, 0.03, p.1]).collect();
	let line = st.line2(&pts, mat("LineMaterial", vec![("color", s(color)), ("linewidth", n(if live { 2.5 } else { 3.5 })), ("transparent", b(true)), ("opacity", n(if live { 0.72 } else { 0.96 })), ("depthWrite", b(false)), ("depthTest", b(false))]));
	st.add(g, order(line, 9));
	if live {
		return;
	}
	let (first, last) = (points[0], points[points.len() - 1]);
	let disc = st.mesh(g, tg::circle_geometry(0.22, 20), overlay(color, None));
	st.add(g, order(disc.at([first.0, 0.04, first.1]).rot(FLAT), 11));
	let ring = st.mesh(g, tg::ring_geometry(0.27, 0.32, 20, 1), overlay(color, Some(0.72)));
	st.add(g, order(ring.at([first.0, 0.039, first.1]).rot(FLAT), 10));
	let text = st.text(TextSpec { text: "START".into(), font_size: 0.24, color, outline: true });
	st.add(g, order(text.at([first.0, 0.05, first.1 + 0.48]).rot(FLAT), 12));
	if let Some(next) = points.iter().find(|p| math::hypot(p.0 - first.0, p.1 - first.1) > 0.01) {
		let (dx, dz) = (next.0 - first.0, next.1 - first.1);
		let length = math::hypot(dx, dz);
		let (ux, uz) = (dx / length, dz / length);
		let (px, pz) = (-uz, ux);
		let tip_distance = 0.9f64.min(length * 0.72);
		let arrow_length = 0.34f64.min(tip_distance * 0.6);
		let arrow_width = 0.18f64.min(arrow_length * 0.55);
		let tip = (first.0 + ux * tip_distance, first.1 + uz * tip_distance);
		let base = (tip.0 - ux * arrow_length, tip.1 - uz * arrow_length);
		let geo = tg::buffer_geometry(&[tip.0, 0.045, tip.1, base.0 + px * arrow_width, 0.045, base.1 + pz * arrow_width, base.0 - px * arrow_width, 0.045, base.1 - pz * arrow_width], None);
		let m = st.mesh(g, geo, overlay(color, None).with_side());
		st.add(g, order(m, 11));
	}
	let end = st.mesh(g, tg::ring_geometry(0.1, 0.15, 16, 1), overlay(color, None));
	st.add(g, order(end.at([last.0, 0.04, last.1]).rot(FLAT), 10));
}

/// planview.jsx `WaypointPath`.
fn waypoint_path(st: &mut Stage, parent: usize, waypoints: &[Value], start: (f64, f64), active: Option<&str>) {
	let g = st.add(parent, Node::group());
	let mut pts: Vec<V3> = vec![[start.0, 0.02, start.1]];
	pts.extend(waypoints.iter().map(|w| [num(w, "x"), 0.02, num(w, "z")]));
	if pts.len() > 1 {
		let line = st.line2(&pts, mat("LineMaterial", vec![("color", s(WAYPOINT_COLOR)), ("linewidth", n(2.5)), ("transparent", b(true)), ("opacity", n(0.9)), ("depthWrite", b(false)), ("depthTest", b(false))]));
		st.add(g, order(line, 9));
	}
	for (i, w) in waypoints.iter().enumerate() {
		let on = w.get("id").and_then(Value::as_str).is_some_and(|id| Some(id) == active);
		let wg = st.add(g, Node::group().at([num(w, "x"), 0.0, num(w, "z")]));
		let disc = st.mesh(wg, tg::circle_geometry(if on { 0.2 } else { 0.15 }, 20), overlay(if on { "#ffd76c" } else { WAYPOINT_COLOR }, None));
		st.add(wg, order(disc.at([0.0, 0.045, 0.0]).rot(FLAT), 11));
		let text = st.text(TextSpec { text: (i + 1).to_string(), font_size: 0.26, color: if on { "#ffd76c" } else { WAYPOINT_COLOR }, outline: true });
		st.add(wg, order(text.at([0.0, 0.05, 0.3]).rot(FLAT), 12));
	}
}

/// planview.jsx `ObjectPathLine`.
fn object_path_line(st: &mut Stage, parent: usize, path: &Value, selected: Option<usize>, hover: Option<usize>, lit: bool) {
	let points = route_points(path);
	if points.len() < 2 {
		return;
	}
	let curve = op::path_curve(&points);
	if curve.points.len() < 2 {
		return;
	}
	let route = as_path(path);
	let marks: Vec<Option<op::P3>> = op::path_mark_fractions(path).iter().map(|t| op::path_point_at_fraction(&route, *t)).collect();
	let g = st.add(parent, Node::group());
	let rail: Vec<(f64, f64)> = curve.points.iter().map(|p| (p.x, p.z)).collect();
	rail_line(st, g, &rail, false, if lit { OBJECT_PATH_LIT_COLOR } else { OBJECT_PATH_COLOR });
	for (index, point) in marks.iter().enumerate() {
		let Some(point) = point else { continue };
		let radius = if Some(index) == selected { 0.13 } else if Some(index) == hover { 0.12 } else { 0.1 };
		let color = if Some(index) == selected { OBJECT_PATH_SELECTED_COLOR } else if Some(index) == hover { "#d4f7e2" } else { "#2f8f5b" };
		let disc = st.mesh(g, tg::circle_geometry(radius, 14), overlay(color, None));
		st.add(g, order(disc.at([point.x, 0.042, point.z]).rot(FLAT), 12));
	}
}

/// The board's nodes.
pub fn board(p: &BoardProps, ptr: &BoardPointer) -> Stage {
	let mut st = Stage::new();
	let root = st.add(Graph::ROOT, Node::group());
	let (cx, cz, yaw) = p.cam.unwrap_or((0.0, 0.0, 0.0));
	let cam_pos = st.add(root, Node::group().at(if p.cam.is_some() { [cx, 0.0, cz] } else { [0.0; 3] }));
	plan_label(&mut st, cam_pos, "CAM", CAMERA_COLOR, -0.72, false);
	let cam_rot = st.add(cam_pos, Node::group().rot([0.0, if p.cam.is_some() { yaw } else { 0.0 }, 0.0]));
	frustum_wedge(&mut st, cam_rot, p.fov_deg, ptr.drag.as_ref().is_some_and(|d| d.0 == "cam"));
	let (dg, tn) = ptr.state("cam");
	puck(&mut st, cam_rot, CAMERA_COLOR, dg, tn, true, HANDLE_DIST);
	for (list_index, entry) in p.characters.iter().enumerate() {
		if entry.get("hidden").and_then(Value::as_bool) == Some(true) {
			continue;
		}
		let id = entry.get("id").and_then(Value::as_str).unwrap_or("");
		let puck_id = match list_index {
			0 => "a".to_string(),
			1 => "b".to_string(),
			_ => format!("char:{id}"),
		};
		let color = if list_index == 0 { SUBJECT_ONE_COLOR } else { SUBJECT_TWO_COLOR };
		let g = st.add(root, Node::group().at([num(entry, "x"), 0.0, num(entry, "z")]));
		plan_label(&mut st, g, &format!("S{}", list_index + 1), color, -(CAST_RING_OUTER + 0.3), false);
		cast_ring(&mut st, g, color, p.dot_scale);
		let r = st.add(g, Node::group().rot([0.0, (num(entry, "rot") * math::PI) / 180.0, 0.0]));
		let (dg, tn) = ptr.state(&puck_id);
		puck(&mut st, r, color, dg, tn, false, HANDLE_DIST);
	}
	if !p.minimal {
		for object in &p.objects {
			let id = object.get("id").and_then(Value::as_str).unwrap_or("");
			let (dg, tn) = ptr.state(&format!("object:{id}"));
			footprint(&mut st, root, object, p.selected_object_id.as_deref() == Some(id), dg, tn);
		}
		if !p.waypoints.is_empty() {
			waypoint_path(&mut st, root, &p.waypoints, p.path_start, p.active_waypoint_id.as_deref());
		}
		if p.rail_draw || p.rail_points.is_some() {
			if let Some(track) = &p.subject_track {
				movement_guide(&mut st, root, track);
			}
		}
	}
	if let Some(rail) = p.rail_points.as_ref().filter(|r| r.len() > 1) {
		rail_line(&mut st, root, rail, false, RAIL_COLOR);
	}
	if let Some(stroke) = ptr.rail_stroke.as_ref().filter(|r| r.len() > 1) {
		rail_line(&mut st, root, stroke, true, RAIL_COLOR);
	}
	if !p.minimal {
		if let Some(path) = p.object_path.as_ref().filter(|path| route_points(path).len() > 1) {
			object_path_line(&mut st, root, path, p.object_path_selected, ptr.hover_mark, ptr.hover_line);
		}
		if let Some((kx, kz)) = p.key_light {
			let g = st.add(root, Node::group().at([kx, 0.0, kz]));
			let disc = st.mesh(g, tg::circle_geometry(PUCK_R * 0.7, 20), overlay("#f2b544", Some(0.85)));
			st.add(g, order(disc.at([0.0, 0.05, 0.0]).rot(FLAT), 10));
			let angle = math::atan2(-kx, -kz);
			let dist = math::hypot(kx, kz);
			let sg = st.add(g, Node::group().rot([0.0, angle, 0.0]));
			let stem = st.mesh(sg, tg::plane_geometry(0.05, dist), overlay("#f2b544", Some(0.35)));
			st.add(sg, order(stem.at([0.0, 0.045, dist / 2.0]).rot(FLAT), 9));
			plan_label(&mut st, g, "LIGHT", "#f2b544", -0.5, false);
		}
	}
	st.set_layers(PLAN_MASK);
	st
}

/// object-travel.js `sceneObjectsAt(objects, frame, take)` without take tracks (the session hands none): each
/// object where it is drawn at the frame (routed records and everything that rides or hangs under one).
pub fn objects_at(objects: &[Value], frame: f64, frame_count: f64, tracks: &crate::scene::object_travel::Tracks) -> Vec<Value> {
	use crate::scene::object_travel as ot;
	let tracked = |o: &Value| o.get("id").and_then(Value::as_str).and_then(|id| tracks.get(id)).is_some_and(|t| t.pos.is_some());
	let has = |o: &Value, k: &str| !matches!(o.get(k), None | Some(Value::Null) | Some(Value::Bool(false)));
	if !objects.iter().any(|o| has(o, "path") || has(o, "showOnlyInTake") || o.get("id").and_then(Value::as_str).is_some_and(|id| tracks.get(id).is_some())) {
		return objects.to_vec();
	}
	let lookup = |id: &str| objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id));
	let ancestors_travel = |o: &Value| {
		let mut at = o.get("parent").and_then(Value::as_str);
		let mut guard = 0;
		while let Some(pid) = at {
			let Some(p) = lookup(pid) else { break };
			if has(p, "path") || tracked(p) {
				return true;
			}
			at = p.get("parent").and_then(Value::as_str);
			guard += 1;
			if guard > objects.len() {
				break;
			}
		}
		false
	};
	let record_at = |object: &Value, pose: &t::M4| {
		let (pos, q, _) = t::decompose(pose);
		let mut next = object.clone();
		next.set("x", Value::Num(pos[0]));
		next.set("y", Value::Num(pos[1]));
		next.set("z", Value::Num(pos[2]));
		let rx = object.get("rotX").and_then(Value::as_f64).unwrap_or(0.0);
		let rz = object.get("rotZ").and_then(Value::as_f64).unwrap_or(0.0);
		if rx == 0.0 && rz == 0.0 && q[0].abs() < 1e-9 && q[2].abs() < 1e-9 {
			next.set("rot", Value::Num(wrap_degrees((2.0 * math::atan2(q[1], q[3])) / (math::PI / 180.0))));
		} else {
			let e = euler_xyz(q);
			next.set("rotX", Value::Num(e[0] / (math::PI / 180.0)));
			next.set("rot", Value::Num(e[1] / (math::PI / 180.0)));
			next.set("rotZ", Value::Num(e[2] / (math::PI / 180.0)));
		}
		next
	};
	objects
		.iter()
		.map(|object| {
			let id = object.get("id").and_then(Value::as_str).unwrap_or("");
			let rides = object.get("renderer").and_then(Value::as_str) == Some("empty") && !has(object, "path") && crate::handles::route_owner::route_owner_for(objects, Some(id)).is_some_and(|i| objects[i].get("id") != object.get("id"));
			if has(object, "attach") || (!tracked(object) && !ancestors_travel(object) && !rides) {
				let Some(at) = op::object_transform_at(object, frame, frame_count) else { return object.clone() };
				let rx = object.get("rotX").and_then(Value::as_f64).unwrap_or(0.0);
				let rz = object.get("rotZ").and_then(Value::as_f64).unwrap_or(0.0);
				if at.bank == 0.0 && at.pitch == 0.0 && rx == 0.0 && rz == 0.0 {
					let mut next = object.clone();
					next.set("x", Value::Num(at.x));
					next.set("y", Value::Num(at.y));
					next.set("z", Value::Num(at.z));
					if let Some(r) = at.rot {
						next.set("rot", Value::Num(r));
					}
					return next;
				}
				return match ot::scene_object_travel_matrix_at(objects, id, frame, tracks, frame_count) {
					Some(m) => record_at(object, &m),
					None => object.clone(),
				};
			}
			match ot::scene_object_travel_matrix_at(objects, id, frame, tracks, frame_count) {
				Some(m) => record_at(object, &m),
				None => object.clone(),
			}
		})
		.map(|record| {
			let id = record.get("id").and_then(Value::as_str).unwrap_or("").to_string();
			if ot::track_shown(&id, frame, tracks, Some(objects)) {
				record
			} else {
				let mut r = record;
				r.set("hidden", Value::Bool(true));
				r
			}
		})
		.collect()
}

fn wrap_degrees(d: f64) -> f64 {
	((((d + 180.0) % 360.0) + 360.0) % 360.0) - 180.0
}

/// Euler.setFromQuaternion(q, "XYZ").
fn euler_xyz(q: [f64; 4]) -> V3 {
	let [x, y, z, w] = q;
	let m11 = 1.0 - 2.0 * (y * y + z * z);
	let m12 = 2.0 * (x * y - w * z);
	let m13 = 2.0 * (x * z + w * y);
	let m22 = 1.0 - 2.0 * (x * x + z * z);
	let m23 = 2.0 * (y * z - w * x);
	let m32 = 2.0 * (y * z + w * x);
	let m33 = 1.0 - 2.0 * (x * x + y * y);
	let ey = crate::camera::three_math::asin(m13.clamp(-1.0, 1.0));
	if m13.abs() < 0.9999999 {
		[math::atan2(-m23, m33), ey, math::atan2(-m12, m11)]
	} else {
		[math::atan2(m32, m22), ey, 0.0]
	}
}

/// The board's props in a session.
pub fn props(studio: &Studio) -> BoardProps {
	let sc = StageCtx::of(studio);
	let scene = studio.scene();
	let frame = studio.frame as f64;
	let raw_chars: Vec<Value> = scene.path(&["stage", "characters"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let views = crate::scene::stage_characters::character_views(&raw_chars, frame);
	let characters: Vec<Value> = raw_chars
		.iter()
		.map(|entry| {
			let id = entry.get("id");
			let proxy = entry.get("model").and_then(Value::as_str) == Some("proxy-figure");
			match views.iter().find(|v| proxy && v.entry.get("id") == id) {
				Some(v) => {
					let mut e = entry.clone();
					e.set("x", Value::Num(v.position[0]));
					e.set("z", Value::Num(v.position[2]));
					e.set("rot", Value::Num(v.rot));
					e
				}
				None => entry.clone(),
			}
		})
		.collect();
	let objects_raw: Vec<Value> = scene.get("objects").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let frame_count = scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(studio.setup.frame_count as f64);
	let tracks_owned = crate::scene::props::cast_tracks(&raw_chars);
	let tracks = crate::scene::object_travel::Tracks(&tracks_owned);
	let objects: Vec<Value> = objects_at(&objects_raw, frame, frame_count, &tracks).into_iter().filter(|o| !crate::scene::props::is_effectively_hidden(o, &objects_raw, &raw_chars)).collect();
	let shot = studio.shot_camera();
	// cast.js `activeChar`: the character the motion layer has loaded, else the first
	let active = studio.handles.active_character.as_deref().and_then(|id| raw_chars.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id))).or(raw_chars.first());
	let path_start = active.map_or((0.0, 0.0), |a| (num(a, "x"), num(a, "z")));
	// `motion`: the active character's take as the motion layer compiles it (none when it does not compile)
	let has_motion = active.and_then(|a| a.get("motionTake")).filter(|m| !m.is_null()).and_then(crate::scene::character_playback::compile_take_source).is_some();
	let shots = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).unwrap_or(&[]);
	let follow_or_rail = shots.iter().any(|s| matches!(s.path(&["camera", "mode"]).and_then(Value::as_str), Some("follow") | Some("rail")));
	let subject_track = (has_motion && follow_or_rail).then(|| {
		let a = active.unwrap();
		(0..studio.setup.frame_count.max(1)).map(|f| {
			let p = crate::scene::root_path::placement_at(a, f as f64);
			(p.x, p.z)
		}).collect()
	});
	let key = crate::handles::edits::key_light(&studio.doc).map(|k| (num(k, "x"), num(k, "z")));
	BoardProps {
		cam: Some((shot.position[0], shot.position[2], yaw_of(shot.quaternion))),
		fov_deg: sc.fov_deg,
		characters,
		objects,
		selected_object_id: studio.handles.selected_object_id().map(str::to_string),
		waypoints: scene.path(&["shotDocument", "waypoints"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default(),
		path_start,
		active_waypoint_id: None,
		rail_draw: false,
		rail_points: sc.rail.as_ref().map(|r| r.points.clone()),
		subject_track,
		object_path: sc.route.clone(),
		object_path_selected: sc.path_point_index.map(|i| i as usize),
		key_light: key,
		minimal: false,
		dot_scale: 1.0,
	}
}

pub fn stages(studio: &Studio) -> Vec<Stage> {
	vec![board(&props(studio), &BoardPointer::default())]
}

/// Nothing until the session shows the plan pane (only the plan camera draws PLAN_LAYER).
pub fn draw(_ctx: &Ctx) -> Furniture {
	Furniture::default()
}
