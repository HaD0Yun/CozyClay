//! `src/sculpt-geometry.js`, the assembly (lines 116-181: `repeatSculptGeometry`, `buildSculptGroup`). Lane
//! shapes-surface. Every part's mesh: geometry, cut by its op children, coloured, repeated, placed.

use crate::buffer::{Box3, Geometry, Mat4};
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
/// transmission (the picture group's `lookMaterial`, `src/material-look.js`: glass casts no shadow).
pub struct GroupSteps<'a> {
	pub part_geometry: &'a dyn Fn(&Json) -> Result<Geometry, String>,
	pub cut: &'a dyn Fn(Geometry, &Json, &[Json], &mut Vec<String>) -> Geometry,
	pub transmission: &'a dyn Fn(&Json) -> f64,
}

/// `repeatSculptGeometry(geometry, part)`: the copies merged into one geometry in the part's frame.
pub fn repeat_sculpt_geometry(_geometry: Geometry, _part: &Json) -> Geometry {
	todo!("shapes-surface: sculpt-geometry.js repeatSculptGeometry")
}

/// `buildSculptGroup(recipe)` (the default look) from the expanded parts, with the console.warn lines in `warn`.
pub fn build_sculpt_group_with(_parts: &[Json], _steps: &GroupSteps, _warn: &mut Vec<String>) -> Vec<GroupMesh> {
	todo!("shapes-surface: sculpt-geometry.js buildSculptGroup")
}

/// `matrix.decompose(position, quaternion, scale)` of a part's matrix.
pub fn decompose(_m: &Mat4) -> ([f64; 3], [f64; 4], [f64; 3]) {
	todo!("shapes-surface: three Matrix4.decompose")
}
