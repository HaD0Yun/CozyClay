//! A producer's piece of a draw list (map file, read only for lanes): what a figure look, a light object, the stage
//! set, an effect or a glow adds to a frame. The view group merges fragments into one `frame::DrawList` (meshes,
//! textures and materials renumbered); a picture lane builds and checks its fragment on its own.
use crate::frame::{Item, Light, Material, Mesh, Texture};

#[derive(Debug, Clone, Default)]
pub struct Fragment {
	pub meshes: Vec<Mesh>,
	pub textures: Vec<Texture>,
	pub materials: Vec<Material>,
	/// `Item::mesh` and `Item::materials` index this fragment's own lists.
	pub items: Vec<Item>,
	pub lights: Vec<Light>,
}

impl Fragment {
	/// Every item's mesh in world space (positions transformed by the item's matrix), in item order: what a check
	/// compares with the dump's nodes of the same owner.
	pub fn world_positions(&self) -> Vec<Vec<[f32; 3]>> {
		self.items
			.iter()
			.map(|it| {
				let m = &it.transform;
				self.meshes[it.mesh.0 as usize]
					.positions
					.iter()
					.map(|p| {
						let (x, y, z) = (p[0], p[1], p[2]);
						[m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]]
					})
					.collect()
			})
			.collect()
	}
}
