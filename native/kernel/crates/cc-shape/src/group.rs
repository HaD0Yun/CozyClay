//! `src/sculpt-geometry.js`, the assembly (lines 116-181: `repeatSculptGeometry`, `buildSculptGroup`). Lane
//! shapes-surface. Every part's mesh: geometry, cut by its op children, coloured, repeated, placed.

use crate::buffer::{apply_mat4_point, merge_geometries, Box3, Geometry, Mat4};
use crate::colours::{apply_gradient_colours, instance_colours};
use crate::part_geometry::has_builder;
use crate::recipe::part_matrix;
use crate::repeat::repeat_copies;
use crate::scatter::part_id;
use crate::three_quaternion::compose;
use crate::Json;

/// One mesh of the group, as the JS's three.js `Mesh` / `InstancedMesh` carries it.
#[derive(Clone, Debug)]
pub struct GroupMesh {
	pub name: String,
	pub instanced: bool,
	pub position: [f64; 3],
	/// `[x, y, z, w]`.
	pub quaternion: [f64; 4],
	pub scale: [f64; 3],
	pub cast_shadow: bool,
	pub receive_shadow: bool,
	pub vertex_colors: bool,
	/// The ids of the op parts whose parent this part is (the oracle's `solidSteps`).
	pub solid_steps: Vec<String>,
	pub geometry: Geometry,
	pub instances: Option<Instances>,
}

#[derive(Clone, Debug)]
pub struct Instances {
	pub count: usize,
	pub matrix: Vec<f32>,
	pub color: Option<Vec<f32>>,
	pub bounding_box: Box3,
}

/// The steps the assembly calls, each another lane's (or another group's) function, so a test can give them
/// from traces: the part geometry (lane shapes-solids), the solid steps (lane shapes-cut), and the look's
/// transmission (the picture group's `lookMaterial`, `src/material-look.js`: glass casts no shadow), and the repeat
/// copies (lane shapes-recipe, `repeat::repeat_copies`).
pub struct GroupSteps<'a> {
	pub part_geometry: &'a dyn Fn(&Json) -> Result<Geometry, String>,
	pub cut: &'a dyn Fn(Geometry, &Json, &[Json], &mut Vec<String>) -> Geometry,
	pub transmission: &'a dyn Fn(&Json) -> f64,
	pub repeat_copies: &'a dyn Fn(&Json) -> Vec<Mat4>,
}

impl GroupSteps<'static> {
	/// The steps of this crate: `sculpt_part_geometry`, `cut_sculpt_geometry` and `repeat_copies`, with the look's
	/// transmission given by the caller.
	pub fn crate_steps(transmission: &'static dyn Fn(&Json) -> f64) -> GroupSteps<'static> {
		GroupSteps {
			part_geometry: &crate::part_geometry::sculpt_part_geometry,
			cut: &|g, part, parts, warn| crate::csg::cut_sculpt_geometry(g, part, parts, &crate::part_geometry::sculpt_part_geometry, warn),
			transmission,
			repeat_copies: &repeat_copies,
		}
	}
}

/// JS truthiness of a field (`part.op`, `part.repeat`).
pub(crate) fn truthy(v: Option<&Json>) -> bool {
	match v {
		None | Some(Json::Null) => false,
		Some(Json::Bool(b)) => *b,
		Some(Json::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Json::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// `String(value)` of a part field in a warning (`${part.shape}`).
fn js_text(v: Option<&Json>) -> String {
	match v {
		None => "undefined".into(),
		Some(Json::Null) => "null".into(),
		Some(Json::Str(s)) => s.clone(),
		Some(Json::Bool(b)) => b.to_string(),
		Some(Json::Num(n)) => cc_doc::json::fmt_number(*n),
		Some(Json::Arr(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { js_text(Some(x)) }).collect::<Vec<_>>().join(","),
		Some(Json::Obj(_)) => "[object Object]".into(),
	}
}

/// `repeatSculptGeometry(geometry, part)`: the copies merged into one geometry in the part's frame.
pub fn repeat_sculpt_geometry(geometry: Geometry, part: &Json) -> Geometry {
	repeat_sculpt_geometry_with(geometry, part, &repeat_copies)
}

/// `repeatSculptGeometry` with the copies' matrices given (`GroupSteps::repeat_copies`).
pub fn repeat_sculpt_geometry_with(geometry: Geometry, part: &Json, copies_of: &dyn Fn(&Json) -> Vec<Mat4>) -> Geometry {
	if !truthy(part.get("repeat")) {
		return geometry;
	}
	let copies: Vec<Geometry> = copies_of(part)
		.iter()
		.map(|copy| {
			let mut g = geometry.clone();
			g.apply_matrix4(copy);
			g
		})
		.collect();
	// Copies of one geometry always merge (the JS's null answer needs geometries that differ).
	merge_geometries(&copies).unwrap_or_default()
}

/// `buildSculptGroup(recipe)` (the default look) from the expanded parts, with the console.warn lines in `warn`.
/// A part geometry that fails ends the build as the JS's throw does (`try_build_sculpt_group_with`).
pub fn build_sculpt_group_with(parts: &[Json], steps: &GroupSteps, warn: &mut Vec<String>) -> Vec<GroupMesh> {
	try_build_sculpt_group_with(parts, steps, warn).unwrap_or_else(|error| panic!("{error}"))
}

/// `buildSculptGroup(recipe)`: `Err` with the message where the JS throws.
pub fn try_build_sculpt_group_with(all: &[Json], steps: &GroupSteps, warn: &mut Vec<String>) -> Result<Vec<GroupMesh>, String> {
	build(all, steps, warn, true)
}

/// `buildSculptGroup(recipe, { materialFor })`, a flat display mode: the gradients and scatter tints are skipped
/// (`applySculptColours` is not called), so no `color` attribute and no instance colours; `vertexColors` is the
/// caller's material's, false for the materials both callers give (`MeshStandardMaterial` in `src/shared-sculpt.js`,
/// `MeshBasicMaterial` in `src/solid-shape.js`). `steps.transmission` is then the caller's material's transmission.
pub fn try_build_sculpt_group_flat_with(all: &[Json], steps: &GroupSteps, warn: &mut Vec<String>) -> Result<Vec<GroupMesh>, String> {
	build(all, steps, warn, false)
}

fn build(all: &[Json], steps: &GroupSteps, warn: &mut Vec<String>, colours: bool) -> Result<Vec<GroupMesh>, String> {
	let shape = |p: &Json| p.get("shape").and_then(Json::as_str).unwrap_or("").to_string();
	let is_shape = |p: &Json| matches!(p.get("shape"), Some(Json::Str(_)));
	// A shape with no builder is skipped, cutters included, so the rest of the sculpt draws.
	let parts: Vec<Json> = all
		.iter()
		.filter(|part| {
			let s = shape(part);
			if is_shape(part) && (has_builder(&s) || (!truthy(part.get("op")) && s == "scatter")) {
				return true;
			}
			warn.push(format!("sculpt part \"{}\" has unknown shape \"{}\"; skipped", js_text(part.get("id")), js_text(part.get("shape"))));
			false
		})
		.cloned()
		.collect();
	let mut meshes = Vec::new();
	for part in &parts {
		// A cutter (op) is never drawn: it cuts its parent's geometry instead.
		if truthy(part.get("op")) {
			continue;
		}
		let id = part_id(part).to_string();
		let (instanced, mut geometry, instances, vertex_colors);
		if shape(part) == "scatter" {
			// A scatter draws its own InstancedMesh and is never cut; its items take the per-item tint.
			let s = crate::scatter::scatter_mesh(part);
			let color = colours.then(|| instance_colours(&s.matrices, s.count, part));
			vertex_colors = colours && s.geometry.has_attribute("color");
			instanced = true;
			instances = Some(Instances { count: s.count, matrix: s.matrices, color, bounding_box: s.bounding_box });
			geometry = s.geometry;
		} else {
			let built = (steps.part_geometry)(part)?;
			geometry = (steps.cut)(built, part, &parts, warn);
			vertex_colors = colours && apply_gradient_colours(&mut geometry, part);
			instanced = false;
			instances = None;
		}
		// Copies after colours, so a gradient runs along each copy, not across the row.
		geometry = repeat_sculpt_geometry_with(geometry, part, steps.repeat_copies);
		let (position, quaternion, scale) = decompose(&part_matrix(part));
		let solid_steps = all
			.iter()
			.filter(|step| truthy(step.get("op")) && step.get("parent").and_then(Json::as_str) == Some(id.as_str()))
			.map(|step| part_id(step).to_string())
			.collect();
		meshes.push(GroupMesh {
			name: id,
			instanced,
			position,
			quaternion,
			scale,
			cast_shadow: !((steps.transmission)(part) > 0.0),
			receive_shadow: true,
			vertex_colors,
			solid_steps,
			geometry,
			instances,
		});
	}
	Ok(meshes)
}

/// `matrix.decompose(position, quaternion, scale)` of a part's matrix.
pub fn decompose(m: &Mat4) -> ([f64; 3], [f64; 4], [f64; 3]) {
	crate::three_quaternion::decompose(m)
}

/// `new Box3().setFromObject(group)`: each mesh's box (a scatter's fitted box, else its geometry's) moved by the
/// mesh's matrix (composed again from position, quaternion and scale), joined.
pub fn group_box(meshes: &[GroupMesh]) -> Box3 {
	let mut out = Box3::empty();
	for mesh in meshes {
		let local = match &mesh.instances {
			Some(i) => i.bounding_box,
			None => mesh.geometry.bounding_box(),
		};
		if local.is_empty() {
			continue;
		}
		let world = compose(mesh.position, mesh.quaternion, mesh.scale);
		let (a, b) = (local.min, local.max);
		let mut moved = Box3::empty();
		for corner in [[a[0], a[1], a[2]], [a[0], a[1], b[2]], [a[0], b[1], a[2]], [a[0], b[1], b[2]], [b[0], a[1], a[2]], [b[0], a[1], b[2]], [b[0], b[1], a[2]], [b[0], b[1], b[2]]] {
			moved.expand(apply_mat4_point(&world, corner));
		}
		for k in 0..3 {
			out.min[k] = out.min[k].min(moved.min[k]);
			out.max[k] = out.max[k].max(moved.max[k]);
		}
	}
	out
}
