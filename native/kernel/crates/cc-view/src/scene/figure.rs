//! Port of `src/lowvis/studio/figure.js` (the look rig characters are drawn in, and the body that look stands for)
//! and of `src/scene-form.js` `isSlab` (the one look a character may carry of its own), as the draw reads them.
//!
//! The launch value: the page reads `window.__COZYCLAY_FIGURE__` / `__COZYCLAY_MOTION_ENGINE__` (what the server that
//! serves it was started with), a process its own environment (`COZYCLAY_FIGURE`, `COZYCLAY_MOTION_ENGINE`). Here a
//! process reads its environment and a host that is not one (the page's module) hands the value over once with
//! `set_launch_value`. `?figure=` in the page's address is the page's own (not read here).
//!
//! Per-model code of the JS ported as it is (rules 1, 2): the look rig `x-bot-tpose`, `BODY.cube`.

use cc_doc::json::Value;
use std::sync::RwLock;

/// figure.js LOOK_RIG: only characters of this rig have a look's body.
pub const LOOK_RIG: &str = "x-bot-tpose";
/// figure.js DEFAULT_LOOK.
pub const DEFAULT_LOOK: &str = "cube";
/// scene-form.js SLAB_LOOK.
pub const SLAB_LOOK: &str = "slab";

/// figure.js BODY: the body of each look as a share of the rig's own (only the cube look has one).
pub fn body_of(look: Option<&str>) -> Option<f64> {
	(look == Some("cube")).then_some(0.943)
}

static HANDED: RwLock<Option<(String, String)>> = RwLock::new(None);
static PAGE: RwLock<Option<String>> = RwLock::new(None);

/// The look `?figure=<look>` in the page's address names (figure.js `FIGURE`: it only draws that look, over the
/// launched look's body); None: the launched look.
pub fn set_page_figure(look: Option<String>) {
	if let Ok(mut p) = PAGE.write() {
		*p = look;
	}
}

/// figure.js `FIGURE`: the page's `?figure=` look, else `LAUNCHED` (None: the block look).
pub fn page_figure() -> Option<String> {
	if let Ok(p) = PAGE.read() {
		if let Some(look) = p.as_ref() {
			return Some(look.clone());
		}
	}
	launched()
}

/// The launch values a host that has no environment of its own hands over (`COZYCLAY_FIGURE`,
/// `COZYCLAY_MOTION_ENGINE`); None goes back to the process environment.
pub fn set_launch_value(figure: Option<(&str, &str)>) {
	if let Ok(mut h) = HANDED.write() {
		*h = figure.map(|(f, e)| (f.to_string(), e.to_string()));
	}
}

/// figure.js `launchValue(env)`: its COZYCLAY_FIGURE (trimmed); where that names none and the old motion engine is
/// on, "block".
pub fn launch_value_of(figure: Option<&str>, motion_engine: Option<&str>) -> String {
	let named = figure.map(str::trim).unwrap_or("");
	if !named.is_empty() {
		return named.to_string();
	}
	if motion_engine == Some("old") { "block".to_string() } else { String::new() }
}

/// figure.js `launchLook(value)`: nothing is DEFAULT_LOOK, "block" is None (the block look), else the name.
pub fn launch_look(value: &str) -> Option<String> {
	let name = value.trim();
	if name.is_empty() {
		Some(DEFAULT_LOOK.to_string())
	} else if name == "block" {
		None
	} else {
		Some(name.to_string())
	}
}

/// figure.js `LAUNCHED` (and `FIGURE`, the page's address naming no figure): the look of this launch, None for the
/// block look.
pub fn launched() -> Option<String> {
	if let Ok(h) = HANDED.read() {
		if let Some((f, e)) = h.as_ref() {
			return launch_look(&launch_value_of(Some(f), Some(e)));
		}
	}
	let f = std::env::var("COZYCLAY_FIGURE").ok();
	let e = std::env::var("COZYCLAY_MOTION_ENGINE").ok();
	launch_look(&launch_value_of(f.as_deref(), e.as_deref()))
}

/// figure.js `lookBody(look = LAUNCHED)`: BODY[look] ?? 1.
pub fn look_body(look: Option<&str>) -> f64 {
	body_of(look).unwrap_or(1.0)
}

/// figure.js `bodyScale(character)` in the launched look: the scale (1 when not a finite number) times the look's
/// body for a character of the look rig.
pub fn body_scale(entry: &Value) -> f64 {
	body_scale_in(entry, launched().as_deref())
}

/// `bodyScale(character, look)`.
pub fn body_scale_in(entry: &Value, look: Option<&str>) -> f64 {
	let s = super::js::finite(entry.get("scale")).unwrap_or(1.0);
	s * if entry.get("model").and_then(Value::as_str) == Some(LOOK_RIG) { look_body(look) } else { 1.0 }
}

/// figure.js `carriedOver(row, stored, look)`: a stored character row whose scale is of the body `stored` (a stage's
/// figureBody; 1 when not a number above 0) as a row of the look `look`: a row of the look rig gets the scale that
/// stands it as large as before; any other row, or one of the same body, is the row itself.
pub fn carried_over(row: &Value, stored: Option<&Value>, look: Option<&str>) -> Value {
	let from = super::js::finite(stored).filter(|&b| b > 0.0).unwrap_or(1.0);
	let to = look_body(look);
	if from == to || row.get("model").and_then(Value::as_str) != Some(LOOK_RIG) {
		return row.clone();
	}
	let mut out = row.clone();
	out.set("scale", Value::Num(super::js::finite(row.get("scale")).unwrap_or(1.0) * from / to));
	out
}

/// The stage's cast as scenes.js `createSceneStage` opens it under the launched look: each row carried over from the
/// stage's figureBody (`carriedOver(entry, source.figureBody)`). A stage the page has opened already holds this
/// look's body as its figureBody (or none at 1), so its rows come back as they are.
pub fn opened_cast(stage: &Value) -> Vec<Value> {
	let look = launched();
	let stored = stage.get("figureBody");
	stage.get("characters").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|row| carried_over(row, stored, look.as_deref())).collect()
}

/// The look skin.jsx draws a character in: SLAB_LOOK for a box person (scene-form.js isSlab), else the page's
/// FIGURE, or "block" for the block look (`look = FIGURE ?? "block"`).
pub fn drawn_look(entry: &Value) -> String {
	if entry.get("look").and_then(Value::as_str) == Some(SLAB_LOOK) {
		return SLAB_LOOK.to_string();
	}
	page_figure().unwrap_or_else(|| "block".to_string())
}

/// One drawn mesh of a look posed by `setPose` (rig-model.js drawnParts' walk over `body.object3D`): the index of its
/// top group among the look root's children (the joint, parts.js createJointRig adds the 17 joint groups first),
/// whether it and its ancestors under the root are visible, its material (by index: three shares a material object
/// between meshes), its matrixWorld and its geometry's positions without an index (`toNonIndexed`), Float32.
pub struct LookMesh {
	pub top: usize,
	pub shown: bool,
	pub material: usize,
	pub world: super::three_object::M4,
	pub position: Vec<[f32; 3]>,
}

/// `(LOOKS[look] ?? LOOKS.block)({})` posed with `setPose(pos, quat, 0)` and `updateMatrixWorld(true)`: every Mesh with
/// a position attribute in traverse order (the picture group's look port, cc-gpu `looks`).
pub fn look_meshes(look: &str, pos: &[f64], quat: &[f64]) -> Vec<LookMesh> {
	let body = match cc_gpu::looks::build(look, None, None) {
		Some(Ok(b)) => b,
		_ => match cc_gpu::looks::build("block", None, None) {
			Some(Ok(b)) => b,
			_ => return Vec::new(),
		},
	};
	let mut body = body;
	body.set_pose(pos, quat, 0, None);
	let g = &body.graph;
	let world = g.world(body.root, None);
	let children = &g.nodes[body.root].children;
	let mut out = Vec::new();
	for i in g.traverse(body.root) {
		let n = &g.nodes[i];
		if n.kind != cc_gpu::looks::Kind::Mesh {
			continue;
		}
		let (Some(gi), Some(mi)) = (n.geometry, n.material) else { continue };
		let geo = &g.geometries[gi];
		if geo.position.is_empty() {
			continue;
		}
		// the top group under the root, visible all the way up to it
		let (mut top, mut shown) = (i, n.visible);
		while let Some(p) = g.nodes[top].parent.filter(|&p| p != body.root) {
			top = p;
			shown &= g.nodes[top].visible;
		}
		let Some(top) = children.iter().position(|&c| c == top) else { continue };
		let at = |k: usize| [geo.position[k * 3], geo.position[k * 3 + 1], geo.position[k * 3 + 2]];
		let position = match &geo.index {
			Some(ix) => ix.iter().map(|&k| at(k as usize)).collect(),
			None => (0..geo.position.len() / 3).map(at).collect(),
		};
		out.push(LookMesh { top, shown, material: mi, world: world[i], position });
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn launch_values_as_figure_js() {
		assert_eq!(launch_look(&launch_value_of(None, None)).as_deref(), Some("cube"));
		assert_eq!(launch_look(&launch_value_of(Some("  "), Some("old"))), None);
		assert_eq!(launch_look(&launch_value_of(Some(" man "), Some("old"))).as_deref(), Some("man"));
		assert_eq!(launch_look(&launch_value_of(Some("block"), None)), None);
		assert_eq!(look_body(Some("cube")), 0.943);
		assert_eq!(look_body(Some("man")), 1.0);
		assert_eq!(look_body(None), 1.0);
		let e = cc_doc::json::parse(r#"{"model":"x-bot-tpose","scale":2}"#).unwrap();
		assert_eq!(body_scale_in(&e, Some("cube")), 2.0 * 0.943);
		assert_eq!(body_scale_in(&e, Some("stick")), 2.0);
	}

	#[test]
	fn carried_over_as_figure_js() {
		let row = cc_doc::json::parse(r#"{"model":"x-bot-tpose","scale":0.9}"#).unwrap();
		let other = cc_doc::json::parse(r#"{"model":"proxy-figure","scale":0.9}"#).unwrap();
		let n = |v: f64| Value::Num(v);
		// the same body, another model: the row itself
		assert_eq!(carried_over(&row, Some(&n(0.943)), Some("cube")).get("scale"), Some(&n(0.9)));
		assert_eq!(carried_over(&other, None, Some("cube")).get("scale"), Some(&n(0.9)));
		// none stored (the rig's own body) under the cube look; 0.943 stored under a look of the rig's body
		assert_eq!(carried_over(&row, None, Some("cube")).get("scale"), Some(&n(0.9 * 1.0 / 0.943)));
		assert_eq!(carried_over(&row, Some(&n(0.943)), Some("man")).get("scale"), Some(&n(0.9 * 0.943 / 1.0)));
		assert_eq!(carried_over(&row, Some(&n(-1.0)), None).get("scale"), Some(&n(0.9)));
	}
}
