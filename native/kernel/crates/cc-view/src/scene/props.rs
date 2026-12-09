//! Port of `src/props.jsx` (465 lines at 251d40bb), lane screen-scene: the scene objects as the stage draws them.
//! SetProps holds one SceneObject per shown record: a group at the record's place (or where its travel puts it this
//! frame: object-travel.js), marked `sceneObjectId`, holding the record's content (a primitive, an Empty's marker, a
//! light, an effect's marker, a text card, a cutout card) and, when selected, the selection cage. With the App's
//! side of it: `stageSceneObjects` (App.jsx 1917-1946: object-travel.js sceneObjectsAt, then object-hidden.js
//! isEffectivelyHidden) and the take's object tracks (motion3/object-tracks.js).
//!
//! Not ported here, and listed: a sculpt part's mesh (the shape group's; each part is drawn over a stand-in geometry,
//! cc-shape's expandSculptParts), imported meshes (MESH_KIND), the effects' particles (EffectsLayer, the picture group's), the
//! pose-mode fade, materials (primitive-look.js and auto-flat.js are the picture group's: a Material::Program with the
//! JS parameters stands in).

use super::character_playback::Take;
use super::js::{finite, nullish, num_or};
use super::object_travel::{object_tracks_of, scene_object_travel_matrix_at, track_shown, Track, Tracks};
use super::scene_lights::{scene_light, GIZMO_MASK};
use super::three_geometry::{self as g, box_geometry, edges_geometry};
use super::three_object::{self as t, Draws, Graph, Mat, Node};
use super::EditorShow;
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;
/// scene-objects.js EMPTY_MARKER_SIZE.
pub const EMPTY_MARKER_SIZE: f64 = 0.3;

fn renderer(o: &Value) -> &str {
	o.get("renderer").and_then(Value::as_str).unwrap_or("")
}
fn id_of(o: &Value) -> &str {
	o.get("id").and_then(Value::as_str).unwrap_or("")
}

/// object-hidden.js `isEffectivelyHidden(entity, objects, characters)`.
pub fn is_effectively_hidden(entity: &Value, objects: &[Value], characters: &[Value]) -> bool {
	let character_hidden = |id: &str| characters.iter().any(|c| c.get("id").and_then(Value::as_str) == Some(id) && c.get("hidden").and_then(Value::as_bool) == Some(true));
	let mut seen: Vec<String> = Vec::new();
	let mut current = Some(entity);
	while let Some(cur) = current {
		let mut cur = cur;
		if let Some(id) = cur.get("id").and_then(Value::as_str) {
			if seen.iter().any(|s| s == id) {
				break;
			}
			seen.push(id.to_string());
			if let Some(stored) = objects.iter().find(|o| id_of(o) == id) {
				cur = stored;
			}
		}
		if cur.get("hidden").and_then(Value::as_bool) == Some(true) {
			return true;
		}
		if let Some(cid) = cur.get("attach").and_then(|a| a.get("characterId")).and_then(Value::as_str) {
			if character_hidden(cid) {
				return true;
			}
		}
		let Some(pid) = cur.get("parent").and_then(Value::as_str) else { break };
		current = objects.iter().find(|o| id_of(o) == pid);
	}
	false
}

fn clay(color: &Value, side: &str) -> Mat {
	Mat::new("MeshStandardMaterial", "src/props.jsx#Primitive", vec![("color", color.clone()), ("roughness", Value::Num(0.82)), ("side", Value::str(side))])
}

/// primitive-look.js usePrimitiveLook's `active` (`!autoColor && Boolean(material || finish)`): the record's preset
/// name ("" when it names only a finish), or None (the plain clay).
fn primitive_look(object: &Value) -> Option<&str> {
	let text = |k: &str| object.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
	let auto = object.get("autoColor").is_some_and(|a| match a {
		Value::Null => false,
		Value::Bool(b) => *b,
		Value::Str(s) => !s.is_empty(),
		Value::Num(n) => *n != 0.0 && !n.is_nan(),
		_ => true,
	});
	if auto || (text("material").is_none() && text("finish").is_none()) {
		return None;
	}
	Some(text("material").unwrap_or(""))
}

/// The look a primitive takes (primitive-look.js usePrimitiveLook): a surface preset when the record names a
/// material or finish and auto colour is off. Only whether it transmits (glass casts no shadow) changes the draw.
fn look_transmits(object: &Value) -> bool {
	let active = nullish(object.get("autoColor")).is_none() && (nullish(object.get("material")).is_some() || nullish(object.get("finish")).is_some());
	active && object.get("material").and_then(Value::as_str) == Some("glass")
}

/// primitive-look.js `depthRankProps(rank)` (and shared-sculpt.js `tintSculpt`'s offset): a ranked part's material
/// is pulled toward the camera by a polygon offset of `-rank` (coplanar_depth.rs).
fn with_depth_rank(mut mat: Mat, rank: u32) -> Mat {
	if rank > 0 {
		let r = -(rank as f64);
		mat.params.extend([("polygonOffset".to_string(), Value::Bool(true)), ("polygonOffsetFactor".to_string(), Value::Num(r)), ("polygonOffsetUnits".to_string(), Value::Num(r))]);
	}
	mat
}

/// JS `Primitive`: each kind built with its base on the local floor; `depth_rank` its coplanar depth rank.
fn primitive(graph: &mut Graph, parent: usize, kind: &str, object: &Value, depth_rank: u32) {
	let side = if kind == "plane" { "double" } else { "front" };
	let cast = !look_transmits(object);
	let color = object.get("autoColor").filter(|v| !v.is_null()).or(object.get("color")).cloned().unwrap_or(Value::Null);
	// usePrimitiveLook: a record naming a surface preset or a finish (auto colour off) takes lookMaterial({ material,
	// finish, color, side, size: PRIMITIVE_SIZE[kind] }); the picture group's material reads the record itself
	let mat = match primitive_look(object) {
		Some(preset) => {
			let kind = if PHYSICAL_LOOKS.contains(&preset) { "MeshPhysicalMaterial" } else { "MeshStandardMaterial" };
			Mat::new(kind, "src/material-look.js#lookMaterial", vec![("material", Value::str(preset)), ("finish", object.get("finish").cloned().unwrap_or(Value::Null)), ("color", object.get("color").cloned().unwrap_or(Value::Null)), ("side", Value::str(side))])
		}
		None => clay(&color, side),
	};
	let mat = with_depth_rank(mat, depth_rank);
	let (geometry, position, rotation, shadows) = match kind {
		"sphere" => (g::sphere_geometry(0.5, 28, 18), [0.0, 0.5, 0.0], None, (cast, true)),
		"cylinder" => (g::cylinder_geometry(0.5, 0.5, 1.0, 26, "CylinderGeometry"), [0.0, 0.5, 0.0], None, (cast, true)),
		"cone" => (g::cone_geometry(0.5, 1.0, 26), [0.0, 0.5, 0.0], None, (cast, true)),
		"plane" => (g::plane_geometry(2.0, 2.0), [0.0, 0.004, 0.0], Some([-math::PI / 2.0, 0.0, 0.0]), (false, true)),
		"capsule" => (g::capsule_geometry(0.35, 0.7, 6, 18), [0.0, 0.7, 0.0], None, (cast, true)),
		_ => (box_geometry(1.0, 1.0, 1.0), [0.0, 0.5, 0.0], None, (cast, true)),
	};
	let gid = graph.geometry(geometry);
	let mut mesh = Node::item("Mesh", gid, vec![mat]).at(position).shadows(shadows.0, shadows.1);
	if let Some(r) = rotation {
		mesh = mesh.rot(r);
	}
	graph.add(parent, mesh);
}

/// JS `Sculpt` (useSharedSculpt over buildSculptGroup): one item per drawn part, named by its placed id, at its
/// object-frame matrix (decomposed, as the JS sets position, quaternion and scale). The part's mesh is the shape
/// group's (an empty geometry stands in, filled by cc-viewport from cc-shape); the material is the picture group's (lookMaterial, or
/// autoFlat under auto-colour). A part drawn through light (a preset whose physical transmission is above 0: glass)
/// casts no shadow.
fn sculpt(graph: &mut Graph, parent: usize, object: &Value, depth_rank: u32) {
	let auto = object.get("autoColor").filter(|v| match v {
		Value::Null => false,
		Value::Bool(b) => *b,
		Value::Str(s) => !s.is_empty(),
		Value::Num(n) => *n != 0.0 && !n.is_nan(),
		_ => true,
	});
	let recipe = object.get("recipe").unwrap_or(&Value::Null);
	let group = graph.add(parent, Node::group());
	// buildSculptGroup's parts (cc-shape): expandSculptParts, then known shapes only, and no cutter drawn
	let expanded = cc_shape::recipe::expand_sculpt_parts(recipe);
	let truthy = |v: Option<&Value>| match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	};
	for part in expanded.iter().filter(|p| {
		let shape = match p.get("shape") {
			Some(Value::Str(s)) => s.as_str(),
			_ => return false,
		};
		(cc_shape::part_geometry::has_builder(shape) || shape == "scatter") && !truthy(p.get("op"))
	}) {
		let d = Drawn { part, id: part.get("id").and_then(Value::as_str).unwrap_or("").to_string(), matrix: cc_shape::recipe::part_matrix(part) };
		let preset = d.part.get("material").and_then(Value::as_str).filter(|m| MATERIAL_LOOKS.contains(m)).unwrap_or("clay");
		let mat = match auto {
			Some(c) => Mat::new("MeshStandardMaterial", "src/auto-flat.js#autoFlat", vec![("color", c.clone())]),
			None => {
				let kind = if PHYSICAL_LOOKS.contains(&preset) { "MeshPhysicalMaterial" } else { "MeshStandardMaterial" };
				let field = |k: &str| d.part.get(k).cloned().unwrap_or(Value::Null);
				let mut params = vec![("material", Value::str(preset)), ("finish", field("finish")), ("color", field("color")), ("size", field("size"))];
				// shared-sculpt.js tintSculpt: the record's colour multiplies the part's own; the blockout grey (and none)
				// leaves it as authored
				if let Some(c) = object.get("color").and_then(Value::as_str).filter(|c| !c.is_empty() && *c != GREY_BOX) {
					params.push(("sculptTint", Value::str(c)));
				}
				Mat::new(kind, "src/material-look.js#lookMaterial", params)
			}
		};
		let mat = with_depth_rank(mat, depth_rank);
		let cast = !(auto.is_none() && preset == "glass");
		let scatter = d.part.get("shape").and_then(Value::as_str) == Some("scatter");
		let gid = graph.geometry(g::Geometry::pending("shape"));
		let mut mesh = Node::item(if scatter { "InstancedMesh" } else { "Mesh" }, gid, vec![mat]).shadows(cast, true);
		let (p, q, sc) = t::decompose(&d.matrix);
		mesh.position = p;
		mesh.quaternion = q;
		mesh.scale = sc;
		mesh.name = d.id.clone();
		mesh.user.push(("sculptPart".into(), Value::str(d.id.clone())));
		if scatter {
			mesh.user.push(("instances".into(), d.part.get("count").cloned().unwrap_or(Value::Null)));
		}
		graph.add(group, mesh);
	}
}

/// applyPoseFade's faded state on the meshes under `node` (three's `isMesh`: Mesh, InstancedMesh, SkinnedMesh): each
/// material's `objectOpacity`, which the picture group's material takes as transparent, its opacity times `own`, no
/// depth write.
fn pose_fade(graph: &mut Graph, node: usize, own: f64) {
	if let Draws::Item { kind, materials, .. } = &mut graph.nodes[node].draws {
		if matches!(*kind, "Mesh" | "InstancedMesh" | "SkinnedMesh") {
			for m in materials.iter_mut() {
				m.params.push(("objectOpacity".into(), Value::Num(own)));
			}
		}
	}
	for child in graph.nodes[node].children.clone() {
		pose_fade(graph, child, own);
	}
}

/// One part of buildSculptGroup: the expanded part (cc-shape), its placed id and object-frame matrix.
struct Drawn<'a> {
	part: &'a Value,
	id: String,
	matrix: [f64; 16],
}

/// object-colors.js GREY_BOX: the blockout grey.
const GREY_BOX: &str = "#c2c6c8";

/// material-presets.js MATERIAL_LOOKS: its names, and those with `physical` fields (MeshPhysicalMaterial).
const MATERIAL_LOOKS: [&str; 14] = ["clay", "wood", "straw", "stone", "brick", "concrete", "metal", "glass", "ceramic", "plastic", "rubber", "fabric", "paper", "foliage"];
const PHYSICAL_LOOKS: [&str; 4] = ["glass", "ceramic", "fabric", "foliage"];

/// JS `EmptyMarker`: three coloured axes and an invisible pick volume, on GIZMO_LAYER.
fn empty_marker(graph: &mut Graph, parent: usize) {
	let half = EMPTY_MARKER_SIZE / 2.0;
	let group = graph.add(parent, Node::group().mark("emptyMarker", Value::Bool(true)));
	let mut positions = Vec::new();
	let mut colors: Vec<[f32; 3]> = Vec::new();
	for (to, color) in [([1.0, 0.0, 0.0], 0xe5594f), ([0.0, 1.0, 0.0], 0x5fb95f), ([0.0, 0.0, 1.0], 0x4f86e5)] {
		let to: [f64; 3] = to;
		positions.extend_from_slice(&[-to[0] * half, -to[1] * half, -to[2] * half, to[0] * half, to[1] * half, to[2] * half]);
		let c = t::color_hex(color);
		let c = [c[0] as f32, c[1] as f32, c[2] as f32];
		colors.push(c);
		colors.push(c);
	}
	let mut geo = g::buffer_geometry(&positions, None);
	geo.color = colors;
	let gid = graph.geometry(geo);
	let mut line = Node::item("LineSegments", gid, vec![Mat::new("LineBasicMaterial", "src/props.jsx#EmptyMarker", vec![("vertexColors", Value::Bool(true)), ("depthTest", Value::Bool(false)), ("depthWrite", Value::Bool(false)), ("transparent", Value::Bool(true)), ("opacity", Value::Num(0.95))])]);
	line.layers = GIZMO_MASK;
	line.render_order = 997;
	graph.add(group, line);
	let pick = graph.geometry(g::sphere_geometry(half * 1.25, 12, 8));
	let mut volume = Node::item("Mesh", pick, vec![Mat::new("MeshBasicMaterial", "src/props.jsx#EmptyMarker", vec![])]).mark("emptyPick", Value::Bool(true));
	volume.layers = GIZMO_MASK;
	volume.visible = false;
	graph.add(group, volume);
}

/// effects/EffectsLayer.jsx `EffectMarker` (the editor marker of an emitter; its particles are the picture group's).
fn effect_marker(graph: &mut Graph, parent: usize, object: &Value) {
	let effect = object.get("effect");
	let trail = effect.and_then(|e| e.get("preset")).and_then(Value::as_str) == Some("trail");
	let half = if trail { 0.05f64.max(effect.and_then(|e| nullish(e.get("width"))).map_or(0.5, super::js::to_number) / 2.0) } else { 0.06 };
	let d = 0.05;
	let mut pts: Vec<[f64; 3]> = vec![[d, 0.0, 0.0], [0.0, d, 0.0], [0.0, d, 0.0], [-d, 0.0, 0.0], [-d, 0.0, 0.0], [0.0, -d, 0.0], [0.0, -d, 0.0], [d, 0.0, 0.0], [0.0, 0.0, d], [0.0, d, 0.0], [0.0, d, 0.0], [0.0, 0.0, -d], [0.0, 0.0, -d], [0.0, -d, 0.0], [0.0, -d, 0.0], [0.0, 0.0, d]];
	if trail {
		pts.extend_from_slice(&[[0.0, -half, 0.0], [0.0, half, 0.0], [-0.03, -half, 0.0], [0.03, -half, 0.0], [-0.03, half, 0.0], [0.03, half, 0.0]]);
	} else {
		pts.extend_from_slice(&[[0.0, d, 0.0], [0.0, 0.16, 0.0], [0.0, 0.16, 0.0], [0.025, 0.12, 0.0], [0.0, 0.16, 0.0], [-0.025, 0.12, 0.0]]);
	}
	let flat: Vec<f64> = pts.iter().flatten().copied().collect();
	let group = graph.add(parent, Node::group().mark("effectMarker", Value::Bool(true)));
	let gid = graph.geometry(g::buffer_geometry(&flat, None));
	let mut line = Node::item("LineSegments", gid, vec![Mat::new("LineBasicMaterial", "src/effects/EffectsLayer.jsx#EffectMarker", vec![("color", Value::str("#7fd4f0")), ("depthTest", Value::Bool(false)), ("depthWrite", Value::Bool(false)), ("transparent", Value::Bool(true)), ("opacity", Value::Num(0.95))])]);
	line.layers = GIZMO_MASK;
	line.render_order = 997;
	graph.add(group, line);
	let pick = graph.geometry(g::sphere_geometry(0.08, 12, 8));
	let mut volume = Node::item("Mesh", pick, vec![Mat::new("MeshBasicMaterial", "src/effects/EffectsLayer.jsx#EffectMarker", vec![])]).mark("emptyPick", Value::Bool(true));
	volume.layers = GIZMO_MASK;
	volume.visible = false;
	graph.add(group, volume);
}

/// text/text-record.js: the typeface's advances and the layout of a text record.
mod text {
	use cc_doc::json::Value;
	const ASCII_ADVANCE: [f64; 95] = [375.0, 307.0, 454.0, 1117.0, 800.0, 1213.0, 1007.0, 289.0, 486.0, 486.0, 828.0, 828.0, 303.0, 525.0, 303.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 304.0, 306.0, 828.0, 828.0, 828.0, 785.0, 1374.0, 1069.0, 938.0, 1043.0, 968.0, 824.0, 778.0, 1057.0, 953.0, 365.0, 760.0, 996.0, 763.0, 1135.0, 949.0, 1094.0, 838.0, 1096.0, 947.0, 915.0, 894.0, 926.0, 997.0, 1399.0, 999.0, 931.0, 906.0, 444.0, 532.0, 446.0, 828.0, 828.0, 288.0, 786.0, 822.0, 828.0, 836.0, 808.0, 525.0, 839.0, 782.0, 326.0, 361.0, 771.0, 363.0, 1174.0, 782.0, 871.0, 824.0, 833.0, 513.0, 775.0, 511.0, 782.0, 828.0, 1150.0, 826.0, 828.0, 753.0, 599.0, 240.0, 597.0, 949.0];
	const RESOLUTION: f64 = 1000.0;
	const ASCENT: f64 = 1090.0;
	const DESCENT: f64 = 333.0;
	const LINE_PITCH: f64 = 1.5;
	fn is_wide(code: u32) -> bool {
		(0x1100..=0x11ff).contains(&code) || (0x2e80..=0xa4cf).contains(&code) || (0xac00..=0xd7af).contains(&code) || (0xf900..=0xfaff).contains(&code) || (0xff00..=0xffef).contains(&code)
	}
	fn advance(c: char) -> f64 {
		let code = c as u32;
		if (32..=126).contains(&code) {
			return ASCII_ADVANCE[(code - 32) as usize] / RESOLUTION;
		}
		if is_wide(code) {
			1.25
		} else {
			0.8
		}
	}
	/// textIsSolid: extruded letters (a depth, every character printable ASCII).
	pub fn is_solid(text: &Value) -> bool {
		let depth = text.get("depth").and_then(Value::as_f64).unwrap_or(0.0);
		let value = text.get("value").and_then(Value::as_str).unwrap_or("");
		depth > 0.0 && value.chars().all(|c| c == '\n' || (32..=126).contains(&(c as u32)))
	}
	/// textLayout: (width, height, rows as (text, x, baseline)).
	pub fn layout(text: &Value) -> (f64, f64, Vec<(String, f64, f64)>) {
		let size = text.get("size").and_then(Value::as_f64).unwrap_or(0.3);
		let value = text.get("value").and_then(Value::as_str).unwrap_or("Text");
		let lines: Vec<&str> = value.split('\n').collect();
		let widths: Vec<f64> = lines.iter().map(|l| l.chars().fold(0.0, |s, c| s + advance(c)) * size).collect();
		let width = widths.iter().copied().fold(size * 0.2, f64::max);
		let height = (lines.len() as f64 - 1.0) * LINE_PITCH * size + ((ASCENT + DESCENT) / RESOLUTION) * size;
		let align = text.get("align").and_then(Value::as_str).unwrap_or("center");
		let descent = (DESCENT / RESOLUTION) * size;
		let rows = lines
			.iter()
			.enumerate()
			.map(|(i, line)| {
				let x = if align == "left" { -width / 2.0 } else if align == "right" { width / 2.0 - widths[i] } else { -widths[i] / 2.0 };
				(line.to_string(), x, descent + (lines.len() as f64 - 1.0 - i as f64) * LINE_PITCH * size)
			})
			.collect();
		(width, height, rows)
	}
}

/// text/text-object.jsx `TextObject`: the flat card, or solid letters (TextGeometry over the bundled typeface).
fn text_object(graph: &mut Graph, parent: usize, object: &Value) {
	let text = object.get("text").unwrap_or(&Value::Null);
	let (width, height, rows) = text::layout(text);
	let color = object.get("autoColor").filter(|v| !v.is_null()).or(object.get("color")).cloned().unwrap_or(Value::Null);
	if text::is_solid(text) {
		// SolidText: one extruded line per row with text, moved onto its left edge and baseline, centred in depth
		let size = text.get("size").and_then(Value::as_f64).unwrap_or(0.3);
		let depth = text.get("depth").and_then(Value::as_f64).unwrap_or(0.0);
		for (row, x, baseline) in rows.iter().filter(|(r, _, _)| !r.trim().is_empty()) {
			let geometry = super::text_geometry::text_geometry(row, size, depth, 6).translate(*x, *baseline, -depth / 2.0);
			let gid = graph.geometry(geometry);
			let mat = Mat::new("MeshStandardMaterial", "src/text/text-object.jsx#SolidText", vec![("color", color.clone()), ("roughness", Value::Num(0.82)), ("metalness", Value::Num(0.0))]);
			graph.add(parent, Node::item("Mesh", gid, vec![mat]).shadows(true, true));
		}
		return;
	}
	let gid = graph.geometry(g::plane_geometry(width, height));
	let mat = Mat::new("MeshStandardMaterial", "src/text/text-object.jsx#FlatText", vec![("color", color), ("roughness", Value::Num(0.82)), ("metalness", Value::Num(0.0)), ("alphaTest", Value::Num(0.15))]);
	graph.add(parent, Node::item("Mesh", gid, vec![mat]).at([0.0, height / 2.0, 0.0]).shadows(true, true));
}

/// JS `Cutout`: the picture card (its texture is the page's asset cache; null until it loads).
fn cutout(graph: &mut Graph, parent: usize, object: &Value) {
	let width = object.get("footprint").and_then(|f| nullish(f.get("width"))).map_or(1.0, super::js::to_number);
	let height = num_or(object.get("height"), 1.0);
	let gid = graph.geometry(g::plane_geometry(width, height));
	let mat = Mat::new("MeshStandardMaterial", "src/props.jsx#Cutout", vec![("color", Value::str("#c2c6c8")), ("roughness", Value::Num(0.92)), ("metalness", Value::Num(0.0))]);
	graph.add(parent, Node::item("Mesh", gid, vec![mat]).at([0.0, height / 2.0, 0.0]).shadows(true, true).mark("cutoutTexture", Value::Null));
}

/// JS `SelectionBox`: the record's box as edges, on GIZMO_LAYER.
fn selection_box(graph: &mut Graph, parent: usize, object: &Value) {
	let r = renderer(object);
	let empty = r == "empty" || r == "light" || r == "effect";
	let height = if empty { EMPTY_MARKER_SIZE } else { num_or(object.get("height"), 1.0).max(0.08) };
	let fp = object.get("footprint");
	let width = if empty { EMPTY_MARKER_SIZE } else { fp.and_then(|f| nullish(f.get("width"))).map_or(1.0, super::js::to_number) };
	let depth = if empty { EMPTY_MARKER_SIZE } else { fp.and_then(|f| nullish(f.get("depth"))).map_or(1.0, super::js::to_number) };
	let gid = graph.geometry(edges_geometry(&box_geometry(width * 1.04, height * 1.04, depth * 1.04), 1.0));
	let mut line = Node::item("LineSegments", gid, vec![Mat::new("LineBasicMaterial", "src/props.jsx#SelectionBox", vec![("color", Value::str("#e7b557")), ("transparent", Value::Bool(true)), ("opacity", Value::Num(0.95)), ("depthTest", Value::Bool(false)), ("depthWrite", Value::Bool(false))])]).at([0.0, if empty { 0.0 } else { height / 2.0 }, 0.0]);
	line.layers = GIZMO_MASK;
	line.render_order = 998;
	graph.add(parent, line);
}

/// The take's tracks of the cast (motion3/object-tracks.js over the installed takes).
pub fn cast_tracks(characters: &[Value]) -> Vec<(String, Track)> {
	let takes: Vec<Take> = characters.iter().filter_map(|c| c.get("motionTake").filter(|m| !m.is_null()).and_then(super::character_playback::compile_take_source)).collect();
	let refs: Vec<&Take> = takes.iter().collect();
	object_tracks_of(&refs)
}

/// JS `SetProps` with the App's stageSceneObjects, at `frame`.
pub fn set_props(graph: &mut Graph, scene: &Value, frame: f64, show: &EditorShow, attach_frame: &dyn Fn(&str, Option<&str>) -> Option<t::M4>) {
	let authored = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let characters = scene.get("stage").and_then(|s| s.get("characters")).and_then(Value::as_arr).unwrap_or(&[]);
	let frame_count = scene.get("shotDocument").and_then(|d| finite(d.get("frameCount"))).unwrap_or(0.0);
	let tracks_owned = cast_tracks(characters);
	let tracks = Tracks(&tracks_owned);
	let selected = show.selection.iter().find_map(|s| s.strip_prefix("object:")).map(str::to_string);
	let set = graph.add(Graph::ROOT, Node::group());
	// SetProps: the coplanar depth ranks of the authored records
	let depth_ranks = super::coplanar_depth::depth_ranks(authored);
	let mut placed: Vec<(&Value, usize)> = Vec::new();
	for object in authored {
		if is_effectively_hidden(object, authored, characters) {
			continue;
		}
		let id = id_of(object);
		// the React props: the record as sceneObjectsAt has it this frame
		let mut group = Node::group().mark("sceneObjectId", Value::str(id));
		group.position = [num_or(object.get("x"), f64::NAN), num_or(object.get("y"), 0.0), num_or(object.get("z"), f64::NAN)];
		group.quaternion = t::q_from_euler([num_or(object.get("rotX"), 0.0) * DEG, num_or(object.get("rot"), f64::NAN) * DEG, num_or(object.get("rotZ"), 0.0) * DEG], t::Order::Xyz);
		group.scale = [num_or(object.get("scaleX"), 1.0), num_or(object.get("scaleY"), 1.0), num_or(object.get("scaleZ"), 1.0)];
		// place(): the travel this frame, the take's visibility
		let attach = object.get("attach").map_or(false, |a| !a.is_null());
		let travelled = if attach { None } else { scene_object_travel_matrix_at(authored, id, frame, &tracks, frame_count) };
		group.visible = track_shown(id, frame, &tracks, Some(authored));
		if group.visible && travelled.is_some() {
			let (p, q, s) = t::decompose(&travelled.unwrap());
			group.position = p;
			group.quaternion = q;
			group.scale = s;
		} else if attach || object.get("path").map_or(false, |p| !p.is_null()) {
			// the authored numbers: while attached, the prop's local transform in the attach frame
			let pos = [num_or(object.get("x"), f64::NAN), num_or(object.get("y"), 0.0), num_or(object.get("z"), f64::NAN)];
			let euler = [num_or(object.get("rotX"), 0.0) * DEG, num_or(object.get("rot"), f64::NAN) * DEG, num_or(object.get("rotZ"), 0.0) * DEG];
			let scale = [num_or(object.get("scaleX"), 1.0), num_or(object.get("scaleY"), 1.0), num_or(object.get("scaleZ"), 1.0)];
			let mut euler_order = t::Order::Xyz;
			let (mut pos, mut euler) = (pos, euler);
			if object.get("path").map_or(false, |p| !p.is_null()) {
				if let Some(at) = super::object_path::object_transform_at(object, frame, frame_count) {
					pos = [at.x, at.y, at.z];
					// the pose object-travel gives a routed record: yaw, then pitch, then roll (+ the route's lean)
					let (rx, ry, rz) = super::object_travel::travel_pose(object, at.rot, at.bank, at.pitch);
					euler = [rx * DEG, ry * DEG, rz * DEG];
					euler_order = t::Order::Yxz;
				}
			}
			let a = object.get("attach").unwrap_or(&Value::Null);
			let rig_frame = a.get("characterId").and_then(Value::as_str).and_then(|c| attach_frame(c, a.get("bone").and_then(Value::as_str)));
			let quat = t::q_from_euler(euler, euler_order);
			match rig_frame {
				Some(frame_m) => {
					let world = t::mul(&frame_m, &t::compose(pos, quat, scale));
					let (p, q, s) = t::decompose(&world);
					group.position = p;
					group.quaternion = q;
					group.scale = s;
				}
				None => {
					group.position = pos;
					group.quaternion = quat;
					group.scale = scale;
				}
			}
		}
		let gid = graph.add(set, group);
		placed.push((object, gid));
	}
	// a light aims once every record stands where this frame puts it (SetProps syncRef)
	let worlds: Vec<(String, t::M4)> = placed.iter().map(|(o, gid)| (id_of(o).to_string(), graph.world(*gid))).collect();
	for (object, gid) in placed {
		let (object, gid): (&Value, usize) = (object, gid);
		let id = id_of(object);
		match renderer(object) {
			"empty" => empty_marker(graph, gid),
			"light" => {
				let world = graph.world(gid);
				// scene-light-place.js aimPoint over aimAtFor: a point, a record's middle (its pivot raised half its
				// authored height, as placed now), or a cast member's hips (attachFrameMatrix with no bone)
				let aim = object.get("light").and_then(|l| nullish(l.get("aim"))).and_then(|a| match a.get("id") {
					None => Some([num_or(a.get("x"), f64::NAN), num_or(a.get("y"), f64::NAN), num_or(a.get("z"), f64::NAN)]),
					Some(target) => {
						let tid = target.as_str().unwrap_or("");
						if let Some((_, w)) = worlds.iter().find(|(k, _)| k == tid) {
							let height = authored.iter().find(|o| id_of(o) == tid).map_or(0.0, |o| num_or(o.get("height"), 0.0));
							return Some(t::apply_m4([0.0, height / 2.0, 0.0], w));
						}
						if !characters.iter().any(|c| c.get("id").and_then(Value::as_str) == Some(tid)) {
							return None;
						}
						attach_frame(tid, None).map(|m| [m[12], m[13], m[14]])
					}
				});
				scene_light(graph, gid, object, &world, aim, frame)
			}
			"effect" => effect_marker(graph, gid, object),
			"cutout" => cutout(graph, gid, object),
			"mesh" => todo!("screen-scene: imported mesh (ImportedMesh; no reader, interface need 6)"),
			"sculpt" => sculpt(graph, gid, object, super::coplanar_depth::rank_of(&depth_ranks, object.get("id"))),
			"text" => text_object(graph, gid, object),
			k @ ("cube" | "sphere" | "capsule" | "cylinder" | "cone" | "plane") => primitive(graph, gid, k, object, super::coplanar_depth::rank_of(&depth_ranks, object.get("id"))),
			_ => {}
		}
		// pose-fade.js applyPoseFade(group, fade, object.opacity ?? 1): outside Pose mode's working fade (and in every
		// image capture) the record's own opacity, on every mesh material under the record
		if let Some(own) = object.get("opacity").and_then(Value::as_f64).filter(|o| *o < 1.0) {
			pose_fade(graph, gid, own);
		}
		// placeObjectLook's glow (the light's half is placed with the light above)
		super::object_glow::place_object_glow(graph, gid, object, frame);
		if selected.as_deref() == Some(id) {
			selection_box(graph, gid, object);
		}
	}
}
