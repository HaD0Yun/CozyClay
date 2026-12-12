//! Port of `src/object-glow.js` (139 lines at 251d40bb), lane screen-scene: a record's glow at a frame. Its draw
//! part: an additive, camera-facing halo (a three.js Sprite, renderOrder 2, no shadows, on the default layer) at the
//! record's centre, `halo` x the record's radius x gain across, the record's scale divided out; and every mesh the
//! record draws on layer 0 stops casting a shadow. The emissive colour and intensity on the record's lit materials are
//! the picture group's materials: they ride along as the materials' `emissive` and `emissiveIntensity` parameters.
//!
//! The JS keeps the glow's state per group across frames (a WeakMap) and removes it when the glow goes; drawn from
//! the record at one frame, the stateless form is the same draw, but for one thing: the halo is added to the record's
//! group when the glow is first placed, so it stands after the selection cage when the record was already selected
//! then and before it otherwise; here it stands before it (listed).

use super::scene_lights::flicker_at;
use super::three_geometry::Geometry;
use super::three_object::{self as t, Draws, Graph, Mat, Node};
use cc_doc::json::Value;

/// HALO_GAIN: halo brightness per unit of glow intensity.
const HALO_GAIN: f64 = 0.2;
/// POINT_RADIUS: the radius of a record with no size of its own (a light, an Empty), metres.
const POINT_RADIUS: f64 = 0.02;
/// Material types with an `emissive` colour (forEachGlowMesh visits those).
const EMISSIVE: [&str; 5] = ["MeshStandardMaterial", "MeshPhysicalMaterial", "MeshLambertMaterial", "MeshPhongMaterial", "MeshToonMaterial"];

/// JS truthiness of a value.
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

fn num(v: Option<&Value>) -> f64 {
	v.map_or(f64::NAN, super::js::to_number)
}

/// three.js Sprite's shared geometry: one quad, interleaved position and uv, six indices.
pub fn sprite_geometry() -> Geometry {
	Geometry {
		kind: "BufferGeometry",
		position: vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]],
		uv: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
		index: Some(vec![0, 1, 2, 0, 2, 3]),
		..Default::default()
	}
}

/// recordSphere: the record's centre height (local) and its radius (world, by the group's scale).
fn record_sphere(object: &Value, scale: t::V3) -> (f64, f64) {
	let foot = object.get("footprint");
	let field = |v: Option<&Value>| match v {
		None | Some(Value::Null) => 0.0,
		Some(x) => super::js::to_number(x),
	};
	let width = field(foot.and_then(|f| f.get("width"))) * scale[0].abs();
	let height = field(object.get("height")) * scale[1].abs();
	let depth = field(foot.and_then(|f| f.get("depth"))) * scale[2].abs();
	let radius = width.max(height).max(depth) / 2.0;
	let radius = if width.is_nan() || height.is_nan() || depth.is_nan() { f64::NAN } else { radius };
	(field(object.get("height")) / 2.0, if radius > 0.0 { radius } else { POINT_RADIUS })
}

/// placeObjectLook's glow half (scene-light-place.js 115-121, placeObjectGlow): `group` is the record's group, drawn
/// as this frame places it. The level is 1 (placedTake writes no level track); a light's flicker multiplies it.
pub fn place_object_glow(graph: &mut Graph, group: usize, object: &Value, frame: f64) {
	let Some(glow) = object.get("glow").filter(|g| truthy(Some(g))) else { return };
	let light = object.get("light").filter(|l| truthy(Some(l)));
	let id = object.get("id").and_then(Value::as_str).unwrap_or("");
	let gain = 1.0 * light.map_or(1.0, |l| flicker_at(id, frame, l.get("flicker"), 24.0));
	let strength = num(glow.get("intensity")) * gain;
	let color = glow.get("color").cloned().unwrap_or(Value::Null);
	// forEachGlowMesh: the meshes under the group on layer 0 (not the halo, not lines), and their lit materials
	let mut stack = vec![group];
	while let Some(n) = stack.pop() {
		stack.extend(graph.nodes[n].children.iter().rev());
		let node = &mut graph.nodes[n];
		let Draws::Item { kind, materials, .. } = &mut node.draws else { continue };
		if !matches!(*kind, "Mesh" | "InstancedMesh" | "SkinnedMesh") || node.layers & 1 == 0 {
			continue;
		}
		node.cast_shadow = false;
		for m in materials.iter_mut().filter(|m| EMISSIVE.contains(&m.kind)) {
			m.params.retain(|(k, _)| k != "emissive" && k != "emissiveIntensity");
			m.params.push(("emissive".into(), color.clone()));
			m.params.push(("emissiveIntensity".into(), Value::Num(strength)));
		}
	}
	let scale = graph.nodes[group].scale;
	let (centre_y, radius) = record_sphere(object, scale);
	let size = 2.0 * radius * num(glow.get("halo")) * gain;
	let geometry = graph.geometry(sprite_geometry());
	let tint = color.as_str().and_then(t::color_style).map(|c| c.map(|v| v * HALO_GAIN * strength));
	let material = Mat::new(
		"SpriteMaterial",
		"src/object-glow.js#makeHalo",
		vec![
			("color", tint.map_or(Value::Null, |c| Value::Arr(c.iter().map(|v| Value::Num(*v)).collect()))),
			("blending", Value::str("additive")),
			("transparent", Value::Bool(true)),
			("depthWrite", Value::Bool(false)),
			("fog", Value::Bool(false)),
		],
	);
	let or_one = |s: f64| if s.abs() == 0.0 || s.is_nan() { 1.0 } else { s.abs() };
	let mut halo = Node::item("Sprite", geometry, vec![material]).at([0.0, centre_y, 0.0]).mark("glowHalo", Value::Bool(true)).mark("beautyOnly", Value::Bool(true));
	halo.scale = [size / or_one(scale[0]), size / or_one(scale[1]), 1.0];
	halo.visible = size > 0.0 && strength > 0.0;
	halo.render_order = 2;
	graph.add(group, halo);
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::oracle::read_json;

	/// test/bus/verify-light-blocked.mjs on the three.js stage: a glowing record is self-lit, so its meshes cast no
	/// shadow (a practical light inside a glowing bulb lights the set); a record without a glow casts as drawn.
	#[test]
	fn a_glowing_record_casts_no_shadow() {
		let place = |glow: &str| {
			let object = cc_doc::json::parse(&format!(r##"{{"id":"ember","renderer":"sphere","height":1,"footprint":{{"width":1,"depth":1}},"glow":{glow}}}"##)).unwrap();
			let mut graph = Graph::new();
			let gid = graph.add(Graph::ROOT, Node::group());
			let geo = graph.geometry(Geometry::default());
			let mesh = graph.add(gid, Node::item("Mesh", geo, vec![Mat::new("MeshStandardMaterial", "", vec![])]).shadows(true, true));
			let rebuilt = graph.add(gid, Node::item("Mesh", geo, vec![Mat::new("MeshStandardMaterial", "", vec![])]).shadows(true, false));
			place_object_glow(&mut graph, gid, &object, 0.0);
			(graph.nodes[mesh].cast_shadow, graph.nodes[rebuilt].cast_shadow, graph.nodes[gid].children.len())
		};
		assert_eq!(place(r##"{"color":"#ff9a3c","intensity":6,"halo":1.5}"##), (false, false, 3), "glowing: no mesh casts, and the halo is added");
		assert_eq!(place("null"), (true, true, 2), "without a glow every mesh casts again");
	}

	/// Seeded glows (tools/glow-ref.mjs: the JS placeObjectGlow on a group holding a mesh, a line and a gizmo-layer
	/// mesh, at a scale): the halo's local transform, visibility, colour and the meshes' shadows.
	///   CC_VIEW_GLOW_REF=<notes>/glow-ref.json cargo test -j 2 -p cc-view --lib object_glow -- --nocapture
	#[test]
	fn glows_as_the_js() {
		let Ok(path) = std::env::var("CC_VIEW_GLOW_REF") else { return };
		let cases = read_json(std::path::Path::new(&path));
		let cases = cases.as_arr().unwrap();
		let mut same = 0;
		for (k, c) in cases.iter().enumerate() {
			let object = c.get("object").unwrap();
			let mut graph = Graph::new();
			let mut g = Node::group();
			g.scale = [0, 1, 2].map(|i| c.get("scale").unwrap().as_arr().unwrap()[i].as_f64().unwrap());
			let gid = graph.add(Graph::ROOT, g);
			let box_geo = graph.geometry(Geometry::default());
			let mesh = graph.add(gid, Node::item("Mesh", box_geo, vec![Mat::new("MeshStandardMaterial", "", vec![])]).shadows(true, true));
			let line = graph.add(gid, Node::item("LineSegments", box_geo, vec![]).shadows(true, false));
			let mut gizmo = Node::item("Mesh", box_geo, vec![]).shadows(true, false);
			gizmo.layers = 32;
			let gizmo = graph.add(gid, gizmo);
			place_object_glow(&mut graph, gid, object, num(c.get("frame")));
			let got = match graph.nodes[gid].children.get(3) {
				None => Value::Null,
				Some(&h) => {
					let n = &graph.nodes[h];
					let Draws::Item { materials, .. } = &n.draws else { unreachable!() };
					Value::obj(vec![
						("position", Value::Arr(n.position.iter().map(|v| Value::Num(*v)).collect())),
						("scale", Value::Arr(n.scale.iter().map(|v| Value::Num(*v)).collect())),
						("visible", Value::Bool(n.visible)),
						("color", materials[0].param("color").cloned().unwrap_or(Value::Null)),
						("renderOrder", Value::Num(n.render_order as f64)),
					])
				}
			};
			let shadows = Value::Arr([mesh, line, gizmo].iter().map(|&i| Value::Bool(graph.nodes[i].cast_shadow)).collect());
			let mine = Value::obj(vec![("halo", got), ("shadows", shadows)]);
			let want = Value::obj(vec![("halo", c.get("halo").cloned().unwrap_or(Value::Null)), ("shadows", c.get("shadows").cloned().unwrap())]);
			match crate::oracle::diff(&want, &mine, "glow", 1e-9) {
				None => same += 1,
				Some(d) => println!("  case {k}: {d:?}"),
			}
		}
		println!("glows: {same} of {} the same", cases.len());
		assert_eq!(same, cases.len());
	}
}
