//! Furniture slot `key_light_puck` (furniture/mod.rs). Owner: lane bind-furniture-edit (PORT-BIND.md).
//!
//! Port of the drawn part of `KeyLightPuck` (src/stage-editor-gizmos.jsx 20-180): the key light as a sun on
//! GIZMO_LAYER, its eight rays, the invisible grab sphere (`keyLightPick`), the drop line to the floor, the dashed
//! ray toward the stage while selected, and the live readout while a drag runs (`GizmoLabel`, carried as an
//! `Overlay::Text`: lettering is bind-export's). Its press and drag are the handles' (stage_editor_gizmos.rs). The
//! JS is the specification.
use super::gizmo::edit_build::{build, fat_line, mat, resolution_of, segment_geometry, Built, Extras, GIZMO_MASK};
use super::{Ctx, Furniture};
use crate::handles::object_patch::to_fixed_text;
use crate::page::session::Studio;
use crate::scene::three_geometry::{cylinder_geometry, sphere_geometry};
use crate::scene::three_object::{self as t, Graph, Node};
use cc_doc::json::Value;
use cc_doc::math;
use cc_gpu::frame as f;

pub fn draw(ctx: &Ctx) -> Furniture {
	build_puck(ctx.studio).furniture()
}

/// `sunColor`: the dim brown lerped toward the sun's colour by its own dial, through `getStyle()` (sRGB bytes).
fn sun_color(intensity: f64, selected: bool) -> String {
	let glow = 0.18f64.max(1f64.min(intensity / 1.12));
	let a = t::color_style("#5c5040").unwrap();
	let b = t::color_style(if selected { "#ffcf5e" } else { "#f2b544" }).unwrap();
	t::style_of(t::color_lerp(a, b, glow))
}

fn layered(mut n: Node) -> Node {
	n.layers = GIZMO_MASK;
	n
}

/// The sun the session shows (`visible={!preview && !lookThroughShot && !sculptMode}`: the session has no preview
/// and no sculpt mode).
pub fn build_puck(s: &Studio) -> Built {
	if s.look_through_shot {
		return Built::default();
	}
	let stage = s.doc.path(&["scene", "stage"]);
	let key = crate::scene::room::create_key_light(stage.and_then(|st| st.get("keyLight")));
	let selected = s.handles.selected == "light";
	let dragging = s.handles.puck_drag.is_some();
	let color = sun_color(key.intensity, selected);
	let basic = |c: &str| mat("MeshBasicMaterial", vec![("color", Value::str(c)), ("toneMapped", Value::Bool(false))]);
	let mut graph = Graph::new();
	let group = graph.add(Graph::ROOT, layered(Node::group().at([key.x, key.y, key.z])));
	let sun = graph.geometry(sphere_geometry(0.16, 20, 16));
	graph.add(group, layered(Node::item("Mesh", sun, vec![basic(&color)])).mark("keyLightPick", Value::Bool(true)));
	let ray = graph.geometry(cylinder_geometry(0.014, 0.014, 0.1, 6, "CylinderGeometry"));
	for i in 0..8 {
		let angle = (i as f64 / 8.0) * math::PI * 2.0;
		let n = layered(Node::item("Mesh", ray, vec![basic(&color)]).at([math::cos(angle) * 0.27, math::sin(angle) * 0.27, 0.0]).rot([0.0, 0.0, angle + math::PI / 2.0])).mark("keyLightPick", Value::Bool(true));
		graph.add(group, n);
	}
	let grab = graph.geometry(sphere_geometry(0.42, 12, 10));
	graph.add(group, layered(Node::item("Mesh", grab, vec![mat("MeshBasicMaterial", vec![("visible", Value::Bool(false))])])).mark("keyLightPick", Value::Bool(true)));
	let drop = graph.geometry(segment_geometry(&[[0.0, 0.0, 0.0], [0.0, -key.y, 0.0]]));
	let line = mat("LineBasicMaterial", vec![("color", Value::str("#f2b544")), ("transparent", Value::Bool(true)), ("opacity", Value::Num(if selected { 0.6 } else { 0.25 }))]);
	graph.add(group, layered(Node::item("LineSegments", drop, vec![line])));
	let mut extras = Extras::default();
	if selected {
		let fat = fat_line(&[[0.0, 0.0, 0.0], [-key.x * 0.86, -key.y * 0.86, -key.z * 0.86]]);
		let gi = graph.geometry(fat.geometry);
		let m = mat("LineMaterial", vec![("color", Value::str("#ffb454")), ("linewidth", Value::Num(1.6)), ("dashed", Value::Bool(true)), ("transparent", Value::Bool(true)), ("opacity", Value::Num(0.45))]);
		let id = graph.add(group, layered(Node::item("Mesh", gi, vec![m])));
		// the segments in the group's frame: the item's world places them
		extras.fat.push((id, fat.segments));
	}
	let mut out = build(&graph, &extras, resolution_of(&s.setup));
	if dragging {
		let text = format!("x {}  y {}  z {}", to_fixed_text(key.x, 1), to_fixed_text(key.y, 1), to_fixed_text(key.z, 1));
		out.overlays.push(f::Overlay::Text { space: f::Space::World, at: [key.x as f32, (key.y + 0.5) as f32, key.z as f32], text, size_px: 12.0, color: [1.0, 1.0, 1.0, 1.0], pick: f::PickId(0) });
	}
	out
}
