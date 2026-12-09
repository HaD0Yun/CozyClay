//! Furniture slot `measurement` (furniture/mod.rs). Owner: lane bind-furniture-edit (PORT-BIND.md).
//!
//! Port of the drawn part of `src/viewport-measurement.jsx`: with the measure tool on, the status text, and once a
//! point is down a sphere per point (`#ffbf47`, no depth test) on GIZMO_LAYER, the fat line between two points and
//! the readout at their middle (`distance.toFixed(3) m`). The two texts are DOM labels in the JS (drei `Html`); here
//! they are `Overlay::Text` (lettering is bind-export's). The points are the handles' (handles/viewport_measurement.rs).
use super::gizmo::edit_build::{build, fat_line, mat, resolution_of, Built, Extras, GIZMO_MASK};
use super::{Ctx, Furniture};
use crate::handles::object_patch::to_fixed_text;
use crate::handles::viewport_measurement::Measure;
use crate::scene::three_geometry::sphere_geometry;
use crate::scene::three_object::{Graph, Node};
use crate::types::Setup;
use cc_doc::json::Value;
use cc_doc::math;
use cc_gpu::frame as f;

pub fn draw(ctx: &Ctx) -> Furniture {
	build_measure(&ctx.studio.handles.measure, &ctx.studio.setup).furniture()
}

fn layered(mut n: Node) -> Node {
	n.layers = GIZMO_MASK;
	n
}

fn text(at: [f64; 3], text: String) -> f::Overlay {
	f::Overlay::Text { space: f::Space::World, at: [at[0] as f32, at[1] as f32, at[2] as f32], text, size_px: 12.0, color: [1.0, 1.0, 1.0, 1.0], pick: f::PickId(0) }
}

pub fn build_measure(m: &Measure, setup: &Setup) -> Built {
	if !m.tools.measure {
		return Built::default();
	}
	let points = &m.points;
	let distance = if points.len() == 2 {
		let d = [points[0][0] - points[1][0], points[0][1] - points[1][1], points[0][2] - points[1][2]];
		Some(math::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]))
	} else {
		None
	};
	let mut graph = Graph::new();
	let mut extras = Extras::default();
	if !points.is_empty() {
		let group = graph.add(Graph::ROOT, layered(Node::group()));
		let ball = graph.geometry(sphere_geometry(0.045, 12, 8));
		for p in points {
			graph.add(group, layered(Node::item("Mesh", ball, vec![mat("MeshBasicMaterial", vec![("color", Value::str("#ffbf47")), ("depthTest", Value::Bool(false))])]).at(*p)));
		}
		if points.len() == 2 {
			let fat = fat_line(points);
			let gi = graph.geometry(fat.geometry);
			let id = graph.add(group, layered(Node::item("Mesh", gi, vec![mat("LineMaterial", vec![("color", Value::str("#ffbf47")), ("linewidth", Value::Num(2.0)), ("depthTest", Value::Bool(false))])])));
			extras.fat.push((id, fat.segments));
		}
	}
	let mut out = build(&graph, &extras, resolution_of(setup));
	// the status label: an Html with no position stands at the scene's origin (ported as it is)
	let status = match points.len() {
		0 => "Ruler: pick the first surface point".to_string(),
		1 => "Ruler: pick the second point".to_string(),
		_ => format!("{} m", to_fixed_text(distance.unwrap_or(0.0), 3)),
	};
	out.overlays.push(text([0.0; 3], status));
	if !points.is_empty() {
		let middle = if points.len() == 2 { [(points[0][0] + points[1][0]) * 0.5, (points[0][1] + points[1][1]) * 0.5, (points[0][2] + points[1][2]) * 0.5] } else { points[0] };
		// ko(...): the English text (the page's default locale)
		let readout = match distance {
			None => "Pick second point".to_string(),
			Some(d) => format!("{} m", to_fixed_text(d, 3)),
		};
		out.overlays.push(text(middle, readout));
	}
	out
}
