//! Skin an instance using its posed node matrices. The file and its bind
//! matrices stay immutable, so several actors can use it at different frames.
use super::{invert, mat4_multiply, Mat4, Model, IDENTITY4};

type Point = [f64; 3];

impl Model {
	/// Mesh-local positions and normals, with a single palette evaluation per
	/// joint. A normal is a direction, so translation must not reach it.
	pub fn posed_vertices(&self, i: usize, worlds: &[Mat4]) -> (Vec<Point>, Vec<Point>) {
		let node = &self.nodes[i];
		let g = node.geometry.as_ref().expect("a drawable node has geometry");
		let Some(skin) = &node.skin else { return (g.positions.clone(), g.normals.clone()) };
		let inverse = invert(&worlds[i]);
		let bind = skin.bind_matrix.as_ref().unwrap_or(&IDENTITY4);
		let matrices: Vec<_> = skin.bones.iter().zip(&skin.inverses).map(|(&bone, offset)| {
			let world = worlds.get(bone)?;
			let posed = mat4_multiply(world, offset);
			Some(mat4_multiply(&inverse, &mat4_multiply(&posed, bind)))
		}).collect();

		let mut positions = g.positions.clone();
		let mut normals = g.normals.clone();
		for (vertex, (joints, weights)) in g.skin_index.iter().zip(&g.skin_weight).take(positions.len()).enumerate() {
			let [x, y, z] = positions[vertex];
			let mut p = [0.0; 3];
			let mut n = [0.0; 3];
			let mut total = 0.0;
			for (&j, &weight) in joints.iter().zip(weights) {
				if weight == 0.0 { continue; }
				let Some(Some(m)) = matrices.get(j as usize) else { continue };
				total += weight;
				for k in 0..3 {
					p[k] += weight * (m[k] * x + m[k + 4] * y + m[k + 8] * z + m[k + 12]);
					if let Some([a, b, c]) = g.normals.get(vertex) {
						n[k] += weight * (m[k] * a + m[k + 4] * b + m[k + 8] * c);
					}
				}
			}
			if total > 0.0 {
				positions[vertex] = p.map(|v| v / total);
			}
			if let Some(normal) = normals.get_mut(vertex) {
				let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
				if length > 0.0 { *normal = n.map(|v| v / length); }
			}
		}
		(positions, normals)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::sh_assets::{Geometry, Kind, Node, Skin};

	#[test]
	fn joint_weights_move_positions_and_rotate_normals_without_mutating_the_bind() {
		let mut mesh = Node::new(Kind::SkinnedMesh, "mesh".into());
		mesh.geometry = Some(Geometry {
			positions: vec![[1.0,0.0,0.0], [0.0,1.0,0.0]],
			normals: vec![[1.0,0.0,0.0]; 2],
			skin_index: vec![[1,0,0,0]; 2],
			skin_weight: vec![[1.0,0.0,0.0,0.0], [0.5,0.5,0.0,0.0]],
			..Geometry::default()
		});
		mesh.skin = Some(Skin { bones: vec![0,1], inverses: vec![IDENTITY4; 2], bind_matrix: None });
		let mut model = Model::default();
		model.nodes = vec![mesh, Node::new(Kind::Bone, "joint".into())];
		let turn = [0.,1.,0.,0., -1.,0.,0.,0., 0.,0.,1.,0., 4.,0.,0.,1.];
		let (p,n) = model.posed_vertices(0, &[IDENTITY4, turn]);
		assert_eq!(p, [[4.,1.,0.], [1.5,0.5,0.]]);
		assert_eq!(n[0], [0.,1.,0.]);
		assert!((n[1][0] - 0.5_f64.sqrt()).abs() < 1e-12);
		assert_eq!(model.posed_vertices(0, &[IDENTITY4;2]).0, model.nodes[0].geometry.as_ref().unwrap().positions);
	}
}
