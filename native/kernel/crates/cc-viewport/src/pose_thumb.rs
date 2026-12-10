//! The pose library's tile pictures (lane tr-cast). Port of `src/pose-thumbs.js` (142 lines at a72278a3): a rig
//! model of the character (cc-pose `rig_model`, the port of rig-model.js) in the thumbnails' clay, put in the pose
//! (cc-pose `poses`: primeBindPose, applyPose over the rest stamp, applyHipsOffset), in a dark room with a sky light,
//! a key light and a floor disc, framed on the posed bones. Drawn as a card picture (thumb.rs, kind "pose", input
//! `{ model, pose }`), 256 x 256 PNG bytes, on the page's WebGPU device; the page's glue is
//! `src/kernel/bind/export.js` `renderPoseThumb`. The JS's queue and per-model cache of rigs are the page's
//! (bind/export.js queues the card pictures; the rig is made per picture here).
use crate::lowvis_viewer::{look_at, Builder};
use cc_doc::json::Value;
use cc_gpu::frame::{Camera, DrawList, Light, Mesh, MeshId, Projection, ShadowKind, Topology};
use cc_gpu::looks::{color_hex, color_mul, color_style, Mat, M4, V3};
use cc_pose::m::poses::{apply_hips_offset_rig, apply_pose_rig, pose_bones_of_json, prime_bind_pose_rig, update_all};
use cc_pose::m::rig_model::build_rig_model_rig;
use cc_pose::types::{NodeKind, Rig};

pub const THUMB_SIZE: u32 = 256;
const BODY_CLAY: &str = "#f2eee6";

fn apply(m: &M4, v: V3) -> V3 {
	[m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12], m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13], m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14]]
}
fn mul(a: &M4, b: &M4) -> M4 {
	cc_gpu::looks::m_mul(a, b)
}

/// The skinned mesh of node `i` in world space as three.js draws it (AttachedBindMode: the bind matrix inverse is
/// the mesh's own world inverse, so the vertex is Σ w · boneWorld · boneInverse · bindMatrix · v), with vertex normals
/// computed from the posed triangles.
fn skinned(rig: &Rig, i: usize) -> Option<Mesh> {
	let m = rig.nodes[i].mesh.as_ref()?;
	let bind = m.bind_matrix.unwrap_or(cc_gpu::looks::IDENTITY);
	let mats: Vec<Option<M4>> = (0..m.bones.len()).map(|b| m.bone_inverses.get(b).map(|inv| mul(&mul(&rig.world[m.bones[b]], inv), &bind))).collect();
	let count = m.position.len() / 3;
	let mut positions = Vec::with_capacity(count);
	for v in 0..count {
		let p = [m.position[v * 3] as f64, m.position[v * 3 + 1] as f64, m.position[v * 3 + 2] as f64];
		let mut out = [0.0; 3];
		for slot in 0..4 {
			let w = m.skin_weight.get(v * 4 + slot).copied().unwrap_or(0.0) as f64;
			if w == 0.0 {
				continue;
			}
			let Some(Some(mat)) = mats.get(m.skin_index[v * 4 + slot] as usize) else { continue };
			let q = apply(mat, p);
			for k in 0..3 {
				out[k] += q[k] * w;
			}
		}
		positions.push([out[0] as f32, out[1] as f32, out[2] as f32]);
	}
	// three's computeVertexNormals: face normals summed per vertex (indexed) or per triangle (not indexed)
	let tris: Vec<[u32; 3]> = if m.index.is_empty() { (0..count as u32 / 3).map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).collect() } else { m.index.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect() };
	let mut normals = vec![[0f32; 3]; count];
	for t in &tris {
		let [a, b, c] = t.map(|k| positions[k as usize]);
		let (e1, e2) = ([c[0] - b[0], c[1] - b[1], c[2] - b[2]], [a[0] - b[0], a[1] - b[1], a[2] - b[2]]);
		let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
		for k in t {
			for d in 0..3 {
				normals[*k as usize][d] += n[d];
			}
		}
	}
	for n in &mut normals {
		let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
		if l > 0.0 {
			*n = [n[0] / l, n[1] / l, n[2] / l];
		}
	}
	Some(Mesh { positions, normals, uvs: vec![], colors: vec![], indices: m.index.clone(), topology: Some(Topology::Triangles), groups: vec![] })
}

/// `thumbRig(model)` posed by `pose` (applyPose of the rest stamp, then the pose's bones and hips offset).
pub fn posed_rig(model: &str, pose: &Value) -> Result<Rig, String> {
	let mut rig = build_rig_model_rig(model, None)?;
	// the rig model is in centimetres
	rig.nodes[0].scale = [0.01; 3];
	update_all(&mut rig);
	prime_bind_pose_rig(&mut rig);
	let rest: Vec<(String, Vec<f64>)> = cc_view::scene::rig_model::POSE_BONES.iter().map(|(id, _)| (id.to_string(), vec![0.0; 3])).collect();
	apply_pose_rig(&mut rig, Some(&rest));
	let bones = pose_bones_of_json(pose.get("bones").unwrap_or(&Value::Null));
	apply_pose_rig(&mut rig, Some(&bones));
	apply_hips_offset_rig(&mut rig, pose.get("rootY").and_then(Value::as_f64).unwrap_or(0.0));
	update_all(&mut rig);
	Ok(rig)
}

/// `frameCamera(rig)`: the camera on the posed bones' box (plus a margin), from the front, a little above.
pub fn frame_camera(rig: &Rig) -> Camera {
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for (i, n) in rig.nodes.iter().enumerate() {
		if n.kind == NodeKind::Bone {
			let w = &rig.world[i];
			for k in 0..3 {
				min[k] = min[k].min(w[12 + k]);
				max[k] = max[k].max(w[12 + k]);
			}
		}
	}
	if (0..3).any(|k| max[k] < min[k]) {
		(min, max) = ([0.0; 3], [0.0; 3]);
	}
	let center = [0, 1, 2].map(|k| (min[k] + max[k]) / 2.0);
	let size = [0, 1, 2].map(|k| max[k] - min[k]);
	let padded = size[0].max(size[1]).max(size[2]) * 0.5 + 0.22;
	let fov = 35.0f64;
	let distance = padded / (fov.to_radians() / 2.0).tan();
	let d = {
		let v = [0.3, 0.42, 1.0];
		let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] as f64).sqrt();
		[v[0] / l, v[1] / l, v[2] / l]
	};
	let position = [0, 1, 2].map(|k| center[k] + d[k] * distance);
	let world = look_at(position, [center[0], center[1] - size[1] * 0.04, center[2]], [0.0, 1.0, 0.0]);
	Camera { world: world.map(|x| x as f32), projection: Projection::Perspective { fov_y_deg: fov as f32, aspect: 1.0, near: 0.01, far: 50.0, zoom: 1.0 }, lens: None, frame_aspect: None }
}

/// The draw list of one pose tile: `poseThumbnail(model, pose)`'s scene and camera.
pub fn pose_thumb_list(model: &str, pose: &Value) -> Result<DrawList, String> {
	let rig = posed_rig(model, pose)?;
	let clay = color_style(BODY_CLAY).unwrap();
	let mut b = Builder::new(frame_camera(&rig), color_style("#101014").unwrap(), ShadowKind::Off);
	let f3 = |c: [f64; 3]| [c[0] as f32, c[1] as f32, c[2] as f32];
	b.list.lights.push(Light::Hemisphere { sky: f3(color_hex(0xffffff)), ground: f3(color_hex(0x3a3a40)), intensity: 1.25, up: [0.0, 1.0, 0.0] });
	b.list.lights.push(Light::Directional { color: f3(color_hex(0xffffff)), intensity: 1.6, position: [2.2, 4.0, 3.0], target: [0.0, 0.0, 0.0], shadow: None });
	let floor = cc_view::scene::three_geometry::circle_geometry(6.0, 48);
	let mesh = b.mesh_view(&floor, Topology::Triangles);
	let mat = b.material(&Mat::standard(color_style("#17171d").unwrap(), 1.0, 0.0));
	let world = cc_gpu::looks::compose([0.0; 3], cc_gpu::looks::q_from_euler_xyz(-std::f64::consts::PI / 2.0, 0.0, 0.0), [1.0; 3]);
	b.item(mesh, mat, &world, false, false);
	for i in 0..rig.nodes.len() {
		if rig.nodes[i].kind != NodeKind::SkinnedMesh || !rig.nodes[i].visible {
			continue;
		}
		let Some(m) = skinned(&rig, i) else { continue };
		// /_Joints$/i: the dark parts in the clay darkened (three's Color.multiplyScalar on the linear colour)
		let joints = rig.nodes[i].name.to_ascii_lowercase().ends_with("_joints");
		let color = if joints { color_mul(clay, 0.45) } else { clay };
		b.list.meshes.push(m);
		let mesh = MeshId(b.list.meshes.len() as u32 - 1);
		let mat = b.material(&Mat::standard(color, 0.82, 0.0));
		b.item(mesh, mat, &cc_gpu::looks::IDENTITY, false, false);
	}
	Ok(b.list)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn a_pose_tile_draws_the_rig() {
		let pose = cc_pose::m::poses::default_pose();
		let list = pose_thumb_list("x-bot-tpose", &pose).unwrap();
		assert_eq!(list.lights.len(), 2);
		// the floor disc and the rig's skinned meshes
		assert!(list.items.len() >= 2);
		assert!(list.meshes.iter().skip(1).all(|m| m.positions.iter().all(|p| p.iter().all(|x| x.is_finite()))));
		assert!(pose_thumb_list("no-such-rig", &pose).is_err());
	}

	#[test]
	fn the_camera_sees_a_standing_figure_from_the_front() {
		let rig = posed_rig("x-bot-tpose", &parse(r#"{"bones":{}}"#).unwrap()).unwrap();
		let cam = frame_camera(&rig);
		// in front (+z), above the floor, about the figure's height away
		assert!(cam.world[14] > 1.0 && cam.world[13] > 0.5, "{:?}", &cam.world[12..15]);
	}
}
