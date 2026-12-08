//! Port of `src/grid-floor.jsx` (96 lines at 251d40bb), lane screen-scene: the grid view's reference grid, a 500 m
//! plane a millimetre over the deck on GIZMO_LAYER, drawn by its own shader (the picture group's program; its
//! uniforms are the JS ones, the colours of `src/grid-view.js`).

use super::room::STAGE_SIZE;
use super::scene_lights::GIZMO_MASK;
use super::three_geometry::plane_geometry;
use super::three_object::{Graph, Mat, Node};
use cc_doc::json::Value;
use cc_doc::math;

/// JS component `GridFloor` (App passes layer GIZMO_LAYER).
pub fn grid_floor(graph: &mut Graph, light: bool) {
	let (minor, major, axis_x, axis_z) = if light { ("#c1c4ca", "#a4a9b2", "#b3454f", "#3f6bb0") } else { ("#3d4046", "#4c5058", "#b3454f", "#3f6bb0") };
	let geometry = graph.geometry(plane_geometry(STAGE_SIZE, STAGE_SIZE));
	let material = Mat::new(
		"ShaderMaterial",
		"src/grid-floor.jsx#GridFloor",
		vec![("minorColor", Value::str(minor)), ("majorColor", Value::str(major)), ("axisXColor", Value::str(axis_x)), ("axisZColor", Value::str(axis_z)), ("fadeDistance", Value::Num(120.0)), ("transparent", Value::Bool(true)), ("depthWrite", Value::Bool(false)), ("fog", Value::Bool(false))],
	);
	let mut mesh = Node::item("Mesh", geometry, vec![material]).rot([-math::PI / 2.0, 0.0, 0.0]).at([0.0, 0.001, 0.0]);
	mesh.name = "grid-floor".into();
	mesh.layers = GIZMO_MASK;
	graph.add(Graph::ROOT, mesh);
}
