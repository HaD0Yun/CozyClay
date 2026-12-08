//! Port of `src/scene-lights.jsx` (156 lines at 251d40bb), lane screen-scene, with `placeSceneLight` of
//! `src/scene-light-place.js` (the light's numbers for the frame): a light record's three.js light and its editor
//! marker (bulb rings and rays, a spot's cone or a directional light's rays, an invisible pick volume), all on
//! GIZMO_LAYER but the light.
//!
//! Not ported: flicker (object-look.js flickerAt over its noise; 0 lights flicker in the corpus: a flickering light
//! here keeps gain 1, listed), a take's level track (`lvl`; placedTake writes none), glow (object-glow.js).

use super::three_geometry::{buffer_geometry, sphere_geometry};
use super::three_object::{self as t, Draws, Graph, LightNode, Mat, Node, V3};
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;
const BULB_RADIUS: f64 = 0.07;
const CONE_LENGTH: f64 = 0.7;
/// object-look.js LIGHT_INTENSITY_SCALE.
pub const LIGHT_INTENSITY_SCALE: f64 = 0.35;
/// dualview.jsx GIZMO_LAYER as a layers mask.
pub const GIZMO_MASK: u32 = 1 << 5;

fn circle(out: &mut Vec<f64>, radius: f64, a: usize, b: usize, y: f64, segments: u32) {
	for i in 0..segments {
		for k in [i, i + 1] {
			let tt = (k as f64 / segments as f64) * math::PI * 2.0;
			let mut p = [0.0, y, 0.0];
			p[a] += math::cos(tt) * radius;
			p[b] += math::sin(tt) * radius;
			out.extend_from_slice(&p);
		}
	}
}

fn bulb_geometry() -> Vec<f64> {
	let mut out = Vec::new();
	circle(&mut out, BULB_RADIUS, 0, 2, 0.0, 24);
	circle(&mut out, BULB_RADIUS, 0, 1, 0.0, 24);
	circle(&mut out, BULB_RADIUS, 1, 2, 0.0, 24);
	for i in 0..8 {
		let tt = (i as f64 / 8.0) * math::PI * 2.0;
		out.extend_from_slice(&[math::cos(tt) * BULB_RADIUS * 1.3, 0.0, math::sin(tt) * BULB_RADIUS * 1.3, math::cos(tt) * BULB_RADIUS * 2.0, 0.0, math::sin(tt) * BULB_RADIUS * 2.0]);
	}
	out
}

fn rays_geometry() -> Vec<f64> {
	let mut out = vec![0.0, 0.0, 0.0, 0.0, -CONE_LENGTH, 0.0, 0.0, -CONE_LENGTH, 0.0, 0.05, -CONE_LENGTH + 0.1, 0.0, 0.0, -CONE_LENGTH, 0.0, -0.05, -CONE_LENGTH + 0.1, 0.0];
	for [x, z] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
		out.extend_from_slice(&[x * BULB_RADIUS * 1.5, 0.0, z * BULB_RADIUS * 1.5, x * BULB_RADIUS * 1.5, -CONE_LENGTH * 0.8, z * BULB_RADIUS * 1.5]);
	}
	out
}

fn cone_geometry(angle_deg: f64) -> Vec<f64> {
	let radius = CONE_LENGTH * math::tan(angle_deg * DEG);
	let mut out = Vec::new();
	circle(&mut out, radius, 0, 2, -CONE_LENGTH, 32);
	for i in 0..4 {
		let tt = (i as f64 / 4.0) * math::PI * 2.0;
		out.extend_from_slice(&[0.0, 0.0, 0.0, math::cos(tt) * radius, -CONE_LENGTH, math::sin(tt) * radius]);
	}
	out
}

fn line_mat(color: &Value, opacity: f64) -> Mat {
	Mat::new("LineBasicMaterial", "src/scene-lights.jsx#LightMarker", vec![("color", color.clone()), ("depthTest", Value::Bool(false)), ("depthWrite", Value::Bool(false)), ("transparent", Value::Bool(true)), ("opacity", Value::Num(opacity))])
}

/// `aim`: where the light points this frame, as a world point, or None for the record's own -Y (scene-light-place.js
/// aimPoint; an aim at a record or a character is resolved by the caller, None when not on stage).
pub fn scene_light(graph: &mut Graph, group: usize, object: &Value, group_world: &t::M4, aim: Option<V3>) {
	let light = object.get("light").unwrap_or(&Value::Null);
	let kind = light.get("type").and_then(Value::as_str).unwrap_or("point");
	let shadow = light.get("shadow").and_then(Value::as_bool).unwrap_or(false);
	let color = light.get("color").cloned().unwrap_or(Value::Null);
	let angle = light.get("angle").and_then(Value::as_f64).unwrap_or(0.0);
	let mut cone_turn: Option<t::Q> = None;
	if object.get("lightCapped").and_then(Value::as_bool) != Some(true) {
		let directional = kind == "directional";
		let num = |k: &str| super::js::to_number(light.get(k).unwrap_or(&Value::Null));
		let gain = 1.0;
		let mut node = LightNode {
			kind: match kind {
				"spot" => "SpotLight",
				"directional" => "DirectionalLight",
				_ => "PointLight",
			},
			color: color.as_str().and_then(t::color_style).unwrap_or([1.0, 1.0, 1.0]),
			intensity: num("intensity") * (if directional { 1.0 } else { LIGHT_INTENSITY_SCALE }) * gain,
			ground: None,
			cast_shadow: shadow,
			distance: if directional { None } else { Some(num("range")) },
			angle: None,
			penumbra: None,
			decay: if directional { None } else { Some(2.0) },
			target: None,
		};
		if kind == "spot" {
			// three.js SpotLight defaults, then placeSceneLight's angle and softness
			node.angle = Some(angle * DEG);
			node.penumbra = Some(num("softness"));
		}
		if kind == "spot" || directional {
			let (pos, quat, _) = t::decompose(group_world);
			let down = [0.0, -1.0, 0.0];
			let mut dir = match aim {
				Some(p) => t::sub(p, pos),
				None => t::apply_quat(down, quat),
			};
			if t::length_sq(dir) < 1e-10 {
				dir = t::apply_quat(down, quat);
			}
			let reach = if directional && aim.is_some() { t::length(dir) } else { 10.0 };
			let dir = t::normalize(dir);
			let target = t::add_scaled(pos, dir, if directional { reach } else { 1.0 });
			node.target = Some(t::compose(target, [0.0, 0.0, 0.0, 1.0], [1.0; 3]));
			cone_turn = Some(t::q_from_unit_vectors(down, t::apply_quat(dir, t::q_invert(quat))));
		}
		let mut n = Node { draws: Draws::Light(node), ..Node::group() };
		n.user.push(("sceneLight".into(), Value::Bool(true)));
		n.user.push(("sceneObjectId".into(), object.get("id").cloned().unwrap_or(Value::Null)));
		n.cast_shadow = shadow;
		graph.add(group, n);
	}
	// LightMarker
	let marker = graph.add(group, Node::group().mark("lightMarker", Value::Bool(true)));
	let bulb = graph.geometry(buffer_geometry(&bulb_geometry(), None));
	let mut line = Node::item("LineSegments", bulb, vec![line_mat(&color, 0.95)]);
	line.layers = GIZMO_MASK;
	line.render_order = 997;
	graph.add(marker, line);
	let cone = match kind {
		"spot" => Some(cone_geometry(angle)),
		"directional" => Some(rays_geometry()),
		_ => None,
	};
	if let Some(c) = cone {
		let mut cg = Node::group().mark("lightCone", Value::Bool(true));
		if let Some(q) = cone_turn {
			cg.quaternion = q;
		}
		let cg = graph.add(marker, cg);
		let geo = graph.geometry(buffer_geometry(&c, None));
		let mut line = Node::item("LineSegments", geo, vec![line_mat(&color, 0.55)]);
		line.layers = GIZMO_MASK;
		line.render_order = 997;
		graph.add(cg, line);
	}
	let pick = graph.geometry(sphere_geometry(0.3 * 0.45, 12, 8));
	let mut volume = Node::item("Mesh", pick, vec![Mat::new("MeshBasicMaterial", "src/scene-lights.jsx#LightMarker", vec![])]).mark("emptyPick", Value::Bool(true));
	volume.visible = false;
	volume.layers = GIZMO_MASK;
	graph.add(marker, volume);
}
