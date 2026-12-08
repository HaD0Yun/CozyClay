//! Furniture slot `held_object` (furniture/mod.rs). Owner: lane bind-furniture-edit (PORT-BIND.md).
//!
//! Port of `HeldTrail` (src/held-object-edit.jsx 92-113): the tip arc of a held object and its key markers, on
//! GIZMO_LAYER, drawn over everything (`depthTest: false`, renderOrder 997). The JS mounts it inside the primary
//! ObjectGizmo, before the gizmo's own root; here it is its own kind, merged after the gizmo (the order among the
//! furniture of two kinds that never overlap on screen). The trail comes from `tipTrail`, which answers only for a
//! track with a hold channel; the kernel's takes write none (scene/held_object_pose.rs), so it draws nothing today,
//! as the JS draws nothing for such a track.
use super::gizmo::edit_build::{build, mat, resolution_of, segment_geometry, Built, Extras, GIZMO_MASK};
use super::{Ctx, Furniture};
use crate::scene::three_geometry::sphere_geometry;
use crate::scene::three_object::{Graph, Node};
use cc_doc::json::Value;

const TRAIL_COLOR: &str = "#ffd23d";

pub fn draw(ctx: &Ctx) -> Furniture {
	let s = ctx.studio;
	let Some(id) = s.handles.selected_object_id() else { return Furniture::default() };
	match crate::handles::held_object_edit::trail_of(&s.doc, id) {
		Some((points, keys)) => build_trail(&points, &keys, &s.setup).furniture(),
		None => Furniture::default(),
	}
}

fn layered(mut n: Node) -> Node {
	n.layers = GIZMO_MASK;
	n
}

pub fn build_trail(points: &[[f64; 3]], keys: &[[f64; 3]], setup: &crate::types::Setup) -> Built {
	let mut graph = Graph::new();
	let group = graph.add(Graph::ROOT, layered(Node::group()));
	let line = graph.geometry(segment_geometry(points));
	let mut n = layered(Node::item("Line", line, vec![mat("LineBasicMaterial", vec![("color", Value::str(TRAIL_COLOR)), ("transparent", Value::Bool(true)), ("opacity", Value::Num(0.8)), ("depthTest", Value::Bool(false)), ("depthWrite", Value::Bool(false))])]));
	n.render_order = 997;
	graph.add(group, n);
	let ball = graph.geometry(sphere_geometry(0.025, 10, 8));
	for k in keys {
		let mut n = layered(Node::item("Mesh", ball, vec![mat("MeshBasicMaterial", vec![("color", Value::str(TRAIL_COLOR)), ("depthTest", Value::Bool(false)), ("depthWrite", Value::Bool(false)), ("transparent", Value::Bool(true))])]).at(*k));
		n.render_order = 997;
		graph.add(group, n);
	}
	build(&graph, &Extras::default(), resolution_of(setup))
}
