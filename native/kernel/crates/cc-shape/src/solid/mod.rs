//! The solid kernel the solid steps run on (lane shapes-cut): booleans of closed triangle meshes carrying vertex
//! properties, in pure Rust so it builds for wasm32-unknown-unknown. The choice, measured on the recorded cut
//! recipes, is in PORT-shapes.md ("The solid kernel"); this folder takes in that code's boolean subset with its
//! licence notice.

/// A mesh as the kernel takes and gives it: `num_prop` floats per vertex (position first), triangles, and per run
/// of triangles whether it comes from the back of a source (a subtracted tool).
#[derive(Clone, Debug, Default)]
pub struct SolidMesh {
	pub num_prop: usize,
	pub vert_properties: Vec<f32>,
	pub tri_verts: Vec<u32>,
	pub run_index: Vec<u32>,
	pub run_flags: Vec<u8>,
}

/// The three operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
	Add,
	Subtract,
	Intersect,
}
