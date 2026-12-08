//! Furniture slot `gizmo` (furniture/mod.rs). Owner: lane bind-furniture-edit (PORT-BIND.md).
//!
//! Port of the drawn part of `src/object-gizmo.jsx` (its render, lines 760-964, and the `useFrame` that scales the
//! root and turns the rings) with `src/object-gizmo-parts.js`'s layout and colours: the arrows, rings and knobs of
//! the transform gizmo and its invisible pick proxies (`gizmoHandleProxy`), for each instance App.jsx mounts (the
//! pick-only instance on the selected cast member, then the primary instance on a scene object or the key light).
//! Which instance stands, its object and tool are the handles' (`Handles::character_gizmo`, `primary_gizmo`); the
//! highlight is the handles' `active_handle` / `hovered`. The JS is the specification; nothing is added.
//!
//! The primary gizmo stands on the selected record as drawn at the frame (`drawn_record`) and on a take-drawn
//! object's pose (`held_of`); the handles' pickers still read the authored record until handles/mod.rs hands them
//! the same (a join note there). `HeldTrail`, which the JS mounts inside this gizmo, is its own kind
//! (furniture/held_object.rs).
#[path = "edit_build.rs"]
pub mod edit_build;
#[path = "edit_compare.rs"]
pub mod edit_compare;

use self::edit_build::{build, mat, resolution_of, torus_geometry, Built, Extras, GIZMO_MASK};
use super::{Ctx, Furniture};
use crate::handles::object_gizmo::{root_scale, Gizmo};
use crate::handles::object_gizmo_parts::*;
use crate::handles::three::Eye;
use crate::page::session::Studio;
use crate::scene::three_geometry::{box_geometry, cone_geometry, cylinder_geometry, plane_geometry, sphere_geometry};
use crate::scene::three_object::{self as t, Graph, Node};
use crate::types::CamState;
use cc_doc::json::Value;
use cc_doc::math;

/// object-gizmo-parts.js AXES colours.
const AXIS_COLORS: [&str; 3] = ["#ff5340", "#54e05c", "#3d8bff"];
/// object-gizmo-parts.js PLANES colours (after the axis each square locks).
fn plane_color(id: &str) -> &'static str {
	match id {
		"xz" => "#54e05c",
		"xy" => "#3d8bff",
		_ => "#ff5340",
	}
}

pub fn draw(ctx: &Ctx) -> Furniture {
	build_gizmos(ctx.studio).furniture()
}

/// The camera a gizmo instance reads (`camRef`: the shot camera when looking through it, else the editor's).
pub fn view_camera(s: &Studio) -> CamState {
	if s.look_through_shot {
		s.shot_camera()
	} else {
		s.eye.cam.clone()
	}
}

/// Every gizmo instance of the session, in App.jsx mount order (the cast member's, then the primary).
pub fn build_gizmos(s: &Studio) -> Built {
	let cam = view_camera(s);
	let mut out = Built::default();
	if let Some((g, _, _)) = s.handles.character_gizmo(&s.doc, s.frame) {
		out.extend(build_gizmo(&g, &cam, s.handles.active_handle.as_deref(), None, &s.setup));
	}
	if let Some(mut g) = s.handles.primary_gizmo(&s.doc) {
		if s.handles.selected_object_id().is_some() {
			g.object = crate::handles::object_gizmo::drawn_record(&s.doc, s.frame, &g.object);
			// App.jsx: `held={cameraGizmoObject || lightGizmoObject ? null : heldEdit.gizmo}`
			let id = s.handles.selected_object_id().unwrap_or("").to_string();
			g.held = crate::handles::held_object_edit::held_of(&s.doc, s.frame, &id);
		}
		out.extend(build_gizmo(&g, &cam, s.handles.active_handle.as_deref(), s.handles.hovered.as_deref(), &s.setup));
	}
	out
}

fn layered(mut n: Node) -> Node {
	n.layers = GIZMO_MASK;
	n
}

/// One ObjectGizmo's drawn nodes (the JS render under `rootRef`, after its `useFrame`).
pub fn build_gizmo(g: &Gizmo, cam: &CamState, active: Option<&str>, hovered: Option<&str>, setup: &crate::types::Setup) -> Built {
	let eye = Eye::of(cam);
	let mode = g.mode.as_str();
	let origin = gizmo_origin(&g.object, g.held.as_ref());
	let turn = gizmo_turn(g.held.as_ref(), mode);
	let s = root_scale(&eye, origin);
	let mut graph = Graph::new();
	let mut root = layered(Node::group().at(origin));
	root.quaternion = turn.unwrap_or([0.0, 0.0, 0.0, 1.0]);
	root.scale = [s, s, s];
	root.render_order = 999;
	let root = graph.add(Graph::ROOT, root);
	let pick = || edit_build::mat("MeshBasicMaterial", vec![("visible", Value::Bool(false))]);
	let visual = |emissive: &str, intensity: f64, opacity: Option<f64>| {
		let mut p = vec![("color", Value::str("#000000")), ("emissive", Value::str(emissive)), ("emissiveIntensity", Value::Num(intensity)), ("toneMapped", Value::Bool(false)), ("depthTest", Value::Bool(false)), ("depthWrite", Value::Bool(false))];
		if let Some(o) = opacity {
			p.push(("transparent", Value::Bool(true)));
			p.push(("opacity", Value::Num(o)));
		}
		mat("MeshStandardMaterial", p)
	};
	let item = |graph: &mut Graph, parent: usize, geometry: crate::scene::three_geometry::Geometry, m: t::Mat, ro: i32| {
		let gi = graph.geometry(geometry);
		let mut n = layered(Node::item("Mesh", gi, vec![m]));
		n.render_order = ro;
		graph.add(parent, n)
	};
	let proxy = |graph: &mut Graph, parent: usize, geometry: crate::scene::three_geometry::Geometry, m: t::Mat, at: t::V3| {
		let gi = graph.geometry(geometry);
		let n = layered(Node::item("Mesh", gi, vec![m]).at(at)).mark("gizmoHandleProxy", Value::Bool(true));
		graph.add(parent, n)
	};
	// the eye in the gizmo's own frame (useFrame), for the rings' near/far split
	let mut look = eye.direction();
	if let Some(q) = turn {
		look = t::apply_quat(look, t::q_invert(q));
	}
	for (i, (axis, dir)) in AXES.iter().enumerate() {
		let quat = t::q_from_unit_vectors([0.0, 1.0, 0.0], *dir);
		let is_active = active == Some(*axis);
		let is_hovered = hovered == Some(*axis);
		let emissive = if is_active { ACTIVE_COLOR } else { AXIS_COLORS[i] };
		let intensity = if is_active { 2.2 } else if is_hovered { 3.6 } else { 2.2 };
		let mut group = layered(Node::group());
		group.quaternion = quat;
		let group = graph.add(root, group);
		if mode == "rotate" {
			let (u, v) = (t::apply_quat([1.0, 0.0, 0.0], quat), t::apply_quat([0.0, 0.0, 1.0], quat));
			let phi = math::atan2(-t::dot(look, v), -t::dot(look, u));
			let ring = graph.add(group, layered(Node::group().rot([math::PI / 2.0, 0.0, phi])));
			item(&mut graph, ring, torus_geometry(RING_R, RING_TUBE, 8, 24, math::PI), visual(emissive, intensity, Some(0.95)), 999);
			let far = item(&mut graph, ring, torus_geometry(RING_R, RING_TUBE, 8, 24, math::PI), visual(emissive, intensity, Some(FAR_HALF_ALPHA)), 999);
			graph.nodes[far].quaternion = t::q_from_euler([0.0, 0.0, math::PI], t::Order::Xyz);
			proxy(&mut graph, ring, torus_geometry(RING_R, PICK_TUBE_R, 6, 32, math::PI * 2.0), pick(), [0.0; 3]);
		} else {
			let shaft = item(&mut graph, group, cylinder_geometry(SHAFT_R, SHAFT_R, ARROW_LEN, 8, "CylinderGeometry"), visual(emissive, intensity, Some(0.95)), 999);
			graph.nodes[shaft].position = [0.0, ARROW_LEN / 2.0, 0.0];
			let (tip_geometry, tip_y) = if mode == "scale" { (box_geometry(BOX_SIZE, BOX_SIZE, BOX_SIZE), BOX_SIZE / 2.0) } else { (cone_geometry(TIP_R, TIP_LEN, 14), TIP_LEN / 2.0) };
			let tip = item(&mut graph, group, tip_geometry, visual(emissive, intensity, Some(0.95)), 999);
			graph.nodes[tip].position = [0.0, ARROW_LEN + tip_y, 0.0];
			proxy(&mut graph, group, cylinder_geometry(PICK_SHAFT_R, PICK_SHAFT_R, ARROW_LEN + TIP_LEN, 8, "CylinderGeometry"), pick(), [0.0, (ARROW_LEN + TIP_LEN) / 2.0, 0.0]);
		}
	}
	if mode == "rotate" {
		let screen_active = active == Some("screen");
		let screen_hovered = hovered == Some("screen");
		let mut q = eye.quaternion;
		if let Some(tq) = turn {
			q = t::q_mul(t::q_invert(tq), q);
		}
		let mut group = layered(Node::group());
		group.quaternion = q;
		let group = graph.add(root, group);
		let m = visual(if screen_active { ACTIVE_COLOR } else { "#f2f2f2" }, if screen_active { 2.2 } else if screen_hovered { 3.6 } else { 2.2 }, Some(0.95));
		item(&mut graph, group, torus_geometry(SCREEN_RING_R, RING_TUBE, 8, 64, math::PI * 2.0), m, 999);
		proxy(&mut graph, group, torus_geometry(SCREEN_RING_R, PICK_TUBE_R, 6, 48, math::PI * 2.0), pick(), [0.0; 3]);
	}
	if mode == "move" {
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
			let key = format!("plane:{}", plane.id);
			let plane_active = active == Some(key.as_str());
			let plane_hovered = hovered == Some(key.as_str());
			let group = graph.add(root, layered(Node::group().at(position).rot(rotation)));
			let m = mat(
				"MeshBasicMaterial",
				vec![
					("color", Value::str(if plane_active { ACTIVE_COLOR } else { plane_color(plane.id) })),
					("transparent", Value::Bool(true)),
					("opacity", Value::Num(if plane_active { 0.6 } else if plane_hovered { 0.55 } else { 0.34 })),
					("side", Value::Num(2.0)),
					("depthTest", Value::Bool(false)),
					("depthWrite", Value::Bool(false)),
				],
			);
			item(&mut graph, group, plane_geometry(PLANE_SIZE, PLANE_SIZE), m, 999);
			let hidden = mat("MeshBasicMaterial", vec![("visible", Value::Bool(false)), ("side", Value::Num(2.0))]);
			proxy(&mut graph, group, plane_geometry(PLANE_SIZE * 1.5, PLANE_SIZE * 1.5), hidden, [0.0; 3]);
		}
	}
	if mode == "scale" && g.object.get("renderer").and_then(Value::as_str) == Some("cutout") {
		let half_w = g.object.path(&["footprint", "width"]).and_then(Value::as_f64).unwrap_or(0.0) / 2.0;
		let half_h = g.object.get("height").and_then(Value::as_f64).unwrap_or(0.0) / 2.0;
		if half_w > 0.0 && half_h > 0.0 {
			// JS: rootRef.current.scale.x of the last drawn frame (the same camera here)
			let unit = if s != 0.0 { s } else { 1.0 };
			let yaw = (g.object.get("rot").and_then(Value::as_f64).unwrap_or(0.0) * math::PI) / 180.0;
			for corner in CARD_CORNERS {
				let key = format!("corner:{}", corner.id);
				let is_active = active == Some(key.as_str());
				let is_hovered = hovered == Some(key.as_str());
				let out_x = (corner.sx * half_w) / unit;
				let p = [out_x * math::cos(yaw), (corner.sy * half_h) / unit, -out_x * math::sin(yaw)];
				let group = graph.add(root, layered(Node::group().at(p)));
				item(&mut graph, group, box_geometry(CORNER_BOX, CORNER_BOX, CORNER_BOX), visual(if is_active { ACTIVE_COLOR } else { "#f2f2f2" }, if is_active { 2.0 } else if is_hovered { 3.4 } else { 2.0 }, None), 999);
				proxy(&mut graph, group, sphere_geometry(PICK_CORNER_R, 8, 6), pick(), [0.0; 3]);
			}
		}
	}
	if mode == "scale" {
		let centre_active = active == Some("centre");
		let centre_hovered = hovered == Some("centre");
		item(&mut graph, root, box_geometry(CENTRE_BOX, CENTRE_BOX, CENTRE_BOX), visual(if centre_active { ACTIVE_COLOR } else { "#f2f2f2" }, if centre_active { 2.0 } else if centre_hovered { 3.4 } else { 2.0 }, None), 999);
		proxy(&mut graph, root, sphere_geometry(PICK_CENTRE_R, 8, 6), pick(), [0.0; 3]);
	}
	build(&graph, &Extras::default(), resolution_of(setup))
}
