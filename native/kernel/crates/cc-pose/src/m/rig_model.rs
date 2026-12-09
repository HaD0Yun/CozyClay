//! Port of `src/rig-model.js` (160 lines at 7ce50923), lane pose-rig: the rig character's model, its bones from the rig
//! JSON and a skin that is the figure the Studio draws. A drawn part hangs on one of the look's joints; the rig has
//! finer bones under some of them (a second spine bone, the shoulders, the toes), so a part is cut into small triangles
//! (no edge over 2 cm) and each goes to the nearest bone among its joint's bone and the finer bones under it, in
//! centimetres. Fingers are left out: a hand is one piece. The result is cc-pose's `Rig` (types.rs): a root group in
//! centimetres (callers scale it by 0.01) holding the root bone and two skinned meshes on one skeleton,
//! `Figure_Surface` (the body) and `Figure_Joints` (the dark parts: soles, eyes).
//!
//! What is read from where (not written twice):
//! - the bones: cc-view's `scene/rig_model.rs` (`build_rig_model`: the rig JSON's bones, `mixamorig<name>`, traverse
//!   order; `RigModel::worlds`: the bind world matrices as updateMatrixWorld computes them);
//! - the look: cc-view's `scene/looks.rs` (`rig17`: JOINTS, REST, SOURCE_REST_QUAT of `src/lowvis/rig17.js`;
//!   `cube_items`: the cube look's pieces as `src/lowvis/looks/cube.js` attaches them to its joint groups, built from
//!   `parts.js` and `block.js`). cc-gpu's `look_cube.rs` and `looks.rs` port the same JS files for the picture.
//!
//! - the other looks (`(LOOKS[look] ?? LOOKS.block)({})` of looks/index.js: block, box, capsule, stick, man, woman,
//!   slab, slab-core, and any unknown name as the block look): cc-view's `scene/figure.rs` `look_meshes` (the picture
//!   group's port of the looks, cc-gpu `looks`, posed and walked as drawnParts walks them).
//!
//! Not kept: the normals and uvs of the skinned meshes: `MeshData` has no field for them and nothing in cc-pose reads
//! them (the picture draws the look, not this skin).
use super::poses;
use crate::trace::{self, TVal};
use crate::types::*;
use cc_doc::math;
use cc_view::scene::looks::{self, rig17};
use cc_view::scene::three_object as t;

/// Bone names carry this prefix, as saved takes and poses name them.
const PREFIX: &str = "mixamorig";
const CM: f64 = 100.0;
/// Longest edge of a skin triangle where a part is shared between bones (cm).
const EDGE: f64 = 2.0;

/// FINGER = /Hand(Thumb|Index|Middle|Ring|Pinky)/ (rule 1 and 2: the Mixamo finger names, per-rig data the JS has).
fn is_finger(name: &str) -> bool {
	["Thumb", "Index", "Middle", "Ring", "Pinky"].iter().any(|f| name.contains(&format!("Hand{f}")))
}

/// One bone sharing a joint's parts: its rig index and its stretch (bind world, cm).
#[derive(Clone, Copy, Debug)]
struct Carrier {
	bone: usize,
	a: V3,
	b: V3,
}

/// carriers: per look joint, the bones that share its parts: the joint's own bone and every bone under it down to the
/// next joint (fingers left out), each with a child bone to run to.
fn carriers(data: &cc_view::scene::rig_model::RigData, worlds: &[M4]) -> Vec<Vec<Carrier>> {
	let joints = &rig17().joints;
	let at = |i: usize| -> V3 { [worlds[i][12], worlds[i][13], worlds[i][14]] };
	joints
		.iter()
		.map(|name| {
			let own = data.names.iter().position(|n| n == name);
			let mut list = Vec::new();
			let Some(own) = own else { return list };
			let mut open = vec![own];
			while let Some(i) = open.pop() {
				let next = &data.children[i];
				if !next.is_empty() || i == own {
					list.push(Carrier { bone: i, a: at(i), b: if next.is_empty() { at(i) } else { at(next[0]) } });
				}
				for &c in next {
					if !joints.contains(&data.names[c]) && !is_finger(&data.names[c]) {
						open.push(c);
					}
				}
			}
			list
		})
		.collect()
}

/// `cut(geometry, edge)`: every triangle cut until no edge is longer than `edge`; the positions as Float32 values.
fn cut(position: &[[f32; 3]], edge: f64) -> Vec<[f32; 3]> {
	let mut out: Vec<[f32; 3]> = Vec::new();
	let p = |i: usize| -> V3 { [position[i][0] as f64, position[i][1] as f64, position[i][2] as f64] };
	let dist = |a: V3, b: V3| math::sqrt(t::distance_sq(a, b));
	let mut i = 0;
	while i + 2 < position.len() {
		let (p0, p1, p2) = (p(i), p(i + 1), p(i + 2));
		let longest = dist(p0, p1).max(dist(p1, p2)).max(dist(p2, p0));
		let n = (math::ceil(longest / edge)).max(1.0) as usize;
		let nf = n as f64;
		let put = |out: &mut Vec<[f32; 3]>, u: usize, v: usize| {
			let (u, v) = (u as f64, v as f64);
			let mut x = [0f32; 3];
			for k in 0..3 {
				x[k] = (position[i][k] as f64 * (1.0 - (u + v) / nf) + position[i + 1][k] as f64 * (u / nf) + position[i + 2][k] as f64 * (v / nf)) as f32;
			}
			out.push(x);
		};
		for u in 0..n {
			for v in 0..(n - u) {
				put(&mut out, u, v);
				put(&mut out, u + 1, v);
				put(&mut out, u, v + 1);
				if u + v + 1 < n {
					put(&mut out, u + 1, v);
					put(&mut out, u + 1, v + 1);
					put(&mut out, u, v + 1);
				}
			}
		}
		i += 3;
	}
	out
}

/// Line3.closestPointToPoint(p, clampToLine = true, target).distanceToSquared(p), as three.js computes it (a line of
/// no length gives NaN: 0 / 0).
fn line_distance_sq(a: V3, b: V3, p: V3) -> f64 {
	let start_p = t::sub(p, a);
	let start_end = t::sub(b, a);
	let start_end2 = t::dot(start_end, start_end);
	let start_end_start_p = t::dot(start_end, start_p);
	let tt = start_end_start_p / start_end2;
	// MathUtils.clamp: Math.max(min, Math.min(max, value))
	let tt = super::motion3_compiler_math::r3::js_max(0.0, super::motion3_compiler_math::r3::js_min(1.0, tt));
	let near = t::add(t::scale(t::sub(b, a), tt), a);
	t::distance_sq(near, p)
}

/// One drawn part of the look at the rig's bind: its colour role, its triangles (cm, bind world, Float32) and the
/// owning bone of each triangle.
struct Part {
	material: String,
	position: Vec<[f32; 3]>,
	bones: Vec<u16>,
}

/// drawnParts: the look's drawn meshes at the rig's bind pose.
fn drawn_parts(data: &cc_view::scene::rig_model::RigData, worlds: &[M4], look: &str) -> Vec<Part> {
	let rig = rig17();
	// Object.fromEntries: a repeated name takes the last index
	let index = |name: &str| data.names.iter().rposition(|n| n == name);
	let share = carriers(data, worlds);
	// the look's joints from the bones (setPose with the bones' bind): world place / CM, world turn x the inverse of
	// the source rest turn, stored as Float32 as the look's arrays hold them
	let joint_pose: Vec<(V3, [f64; 4])> = rig
		.joints
		.iter()
		.enumerate()
		.map(|(j, joint)| {
			let w = &worlds[index(joint).expect("the rig has every look joint")];
			let p = t::div([w[12], w[13], w[14]], CM).map(|v| v as f32 as f64);
			let (_, q, _) = t::decompose(w);
			let r = rig.source_rest_quat[j];
			(p, t::q_mul(q, t::q_invert([r[0], r[1], r[2], r[3]])).map(|v| v as f32 as f64))
		})
		.collect();
	// the look's root is the identity: a joint group's world is its own matrix
	let joint_world: Vec<M4> = joint_pose.iter().map(|&(p, q)| t::mul(&t::IDENTITY, &t::compose(p, q, [1.0; 3]))).collect();
	let to_cm = t::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [CM; 3]);
	if look != "cube" {
		return other_parts(look, &joint_pose, &share, &to_cm);
	}
	let mut parts = Vec::new();
	for item in looks::cube_items() {
		// meshes only (the edge lines are LineSegments), shown ones only (setPose without a grip: the open hands)
		if item.kind != "Mesh" || item.hand.as_ref().is_some_and(|(_, shape)| *shape == "fist") {
			continue;
		}
		let world = t::mul(&joint_world[item.joint], &t::compose(item.position, [0.0, 0.0, 0.0, 1.0], [1.0; 3]));
		let m = t::mul(&to_cm, &world);
		let g = &item.geometry;
		let flat: Vec<[f32; 3]> = match &g.index {
			Some(ix) => ix.iter().map(|&i| g.position[i as usize]).collect(),
			None => g.position.clone(),
		};
		let mut position: Vec<[f32; 3]> = flat.iter().map(|v| t::apply_m4([v[0] as f64, v[1] as f64, v[2] as f64], &m).map(|x| x as f32)).collect();
		let list = &share[item.joint];
		if list.len() > 1 {
			position = cut(&position, EDGE);
		}
		let bones = owners(&position, list);
		parts.push(Part { material: item.material.to_string(), position, bones });
	}
	parts
}

/// The owning bone of each triangle of `position` (drawnParts: the nearest of the joint's carriers to the triangle's
/// middle, in carrier order on a tie).
fn owners(position: &[[f32; 3]], list: &[Carrier]) -> Vec<u16> {
	let at = |i: usize| -> V3 { [position[i][0] as f64, position[i][1] as f64, position[i][2] as f64] };
	(0..position.len() / 3)
		.map(|k| {
			let p = t::div(t::add(t::add(at(k * 3), at(k * 3 + 1)), at(k * 3 + 2)), 3.0);
			let mut best = f64::INFINITY;
			let mut owner = list[0].bone;
			for c in list {
				let d = line_distance_sq(c.a, c.b, p);
				if d < best {
					best = d;
					owner = c.bone;
				}
			}
			owner as u16
		})
		.collect()
}

/// drawnParts of a look other than the cube look: `(LOOKS[look] ?? LOOKS.block)({})` posed by the joints' Float32
/// pose (`joint_world` holds it), its meshes walked in traverse order (cc-view `figure::look_meshes`): a mesh not shown,
/// or under a top group that is not one of the 17 joints, is left out; the rest go to cm in the bind world, are cut
/// where the joint has more than one carrier and are owned triangle by triangle. A part's material is the look's
/// material object (by index).
fn other_parts(look: &str, joint_pose: &[(V3, [f64; 4])], share: &[Vec<Carrier>], to_cm: &M4) -> Vec<Part> {
	let rig = rig17();
	let pos: Vec<f64> = joint_pose.iter().flat_map(|(p, _)| *p).collect();
	let quat: Vec<f64> = joint_pose.iter().flat_map(|(_, q)| *q).collect();
	let mut parts = Vec::new();
	for mesh in cc_view::scene::figure::look_meshes(look, &pos, &quat) {
		if !mesh.shown || mesh.top >= rig.joints.len() {
			continue;
		}
		let m = t::mul(to_cm, &mesh.world);
		let mut position: Vec<[f32; 3]> = mesh.position.iter().map(|v| t::apply_m4([v[0] as f64, v[1] as f64, v[2] as f64], &m).map(|x| x as f32)).collect();
		let list = &share[mesh.top];
		if list.len() > 1 {
			position = cut(&position, EDGE);
		}
		let bones = owners(&position, list);
		parts.push(Part { material: format!("material {}", mesh.material), position, bones });
	}
	parts
}

/// skinned: one skinned mesh of the parts on the rig's skeleton (bones in rig JSON order), bind matrix the identity.
fn skinned(parts: &[&Part], skeleton: &[usize], inverses: &[M4]) -> MeshData {
	let mut mesh = MeshData { bind_matrix: Some(IDENTITY), bones: skeleton.to_vec(), bone_inverses: inverses.to_vec(), ..MeshData::default() };
	for part in parts {
		for (i, p) in part.position.iter().enumerate() {
			mesh.position.extend_from_slice(p);
			mesh.skin_index.extend_from_slice(&[part.bones[i / 3] as f32, 0.0, 0.0, 0.0]);
			mesh.skin_weight.extend_from_slice(&[1.0, 0.0, 0.0, 0.0]);
		}
	}
	mesh
}

/// `buildRigModel(model, look)`: a new rig character model of `model` ("x-bot-tpose", "y-bot-tpose") with the skin of
/// `look` (None: the default `FIGURE ?? "block"`, the launched look, cc-view `figure::launched`; an unknown name is
/// the block look). Refuses another model with the JS's words.
pub fn build_rig_model_rig(model: &str, look: Option<&str>) -> Result<Rig, String> {
	let Some(bones) = cc_view::scene::rig_model::build_rig_model(model) else { return Err(format!("Could not load character model {model}: no such rig")) };
	let launched = cc_view::scene::figure::launched().unwrap_or_else(|| "block".to_string());
	let look = look.unwrap_or(&launched);
	let data = bones.data;
	let worlds = bones.worlds(&IDENTITY);
	let parts = drawn_parts(data, &worlds, look);
	// the body is the material most of the vertices are drawn in; every other part is a dark one
	let mut size: Vec<(&str, usize)> = Vec::new();
	for p in &parts {
		match size.iter_mut().find(|(m, _)| *m == p.material) {
			Some(e) => e.1 += p.position.len(),
			None => size.push((p.material.as_str(), p.position.len())),
		}
	}
	let mut sorted = size.clone();
	sorted.sort_by(|a, b| b.1.cmp(&a.1));
	let main = sorted.first().map(|(m, _)| *m);
	let surface: Vec<&Part> = parts.iter().filter(|p| Some(p.material.as_str()) == main).collect();
	let dark: Vec<&Part> = parts.iter().filter(|p| Some(p.material.as_str()) != main).collect();
	// the rig: the root group, the bones in traverse order, then the skinned meshes
	let mut nodes = vec![RigNode { name: String::new(), kind: NodeKind::Group, parent: None, children: Vec::new(), position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], visible: true, mesh: None }];
	let mut world = vec![IDENTITY];
	let mut node_of = vec![0usize; data.names.len()];
	for &b in &bones.order {
		let i = nodes.len();
		node_of[b] = i;
		let parent = if data.parent[b] < 0 { 0 } else { node_of[data.parent[b] as usize] };
		nodes.push(RigNode { name: format!("{PREFIX}{}", data.names[b]), kind: NodeKind::Bone, parent: Some(parent), children: Vec::new(), position: bones.position[b], quaternion: bones.quaternion[b], scale: [1.0; 3], visible: true, mesh: None });
		nodes[parent].children.push(i);
		world.push(worlds[b]);
	}
	// new Skeleton(bones): the bones in rig JSON order, each inverse the inverse of its bind world
	let skeleton: Vec<usize> = (0..data.names.len()).map(|b| node_of[b]).collect();
	let inverses: Vec<M4> = (0..data.names.len()).map(|b| t::invert(&worlds[b])).collect();
	let mut meshes = vec![("Figure_Surface", skinned(&surface, &skeleton, &inverses))];
	if !dark.is_empty() {
		meshes.push(("Figure_Joints", skinned(&dark, &skeleton, &inverses)));
	}
	for (name, mesh) in meshes {
		let i = nodes.len();
		nodes.push(RigNode { name: name.to_string(), kind: NodeKind::SkinnedMesh, parent: Some(0), children: Vec::new(), position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], visible: true, mesh: Some(mesh) });
		nodes[0].children.push(i);
		world.push(IDENTITY);
	}
	let mut rig = Rig { model: model.to_string(), nodes, parent_world: IDENTITY, world, pose_bind: None };
	poses::update_all(&mut rig);
	Ok(rig)
}

/// `buildRigModel` (rig-model.js) on JS values: the model id and the look's name (undefined: the launched look); the rig as
/// `Rig`, or the refusal.
pub fn build_rig_model(model: &TVal, look: &TVal) -> Result<Rig, String> {
	build_rig_model_rig(model.str(), if look.is_nullish() { None } else { Some(look.str()) })
}

/// The trace adapters: none (no run reached buildRigModel with the trace on: the rig is built before the oracle's hook
/// is set). The skin is measured against the meshes every traced rig carries (the test below).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[];

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::{self, Value};

	/// The skin against the meshes every traced rig carries (motion/ik.js resolveIkRig's rig, args[0]): position,
	/// skinIndex, skinWeight and index of Figure_Surface and Figure_Joints, counts exact, numbers by the trace rule;
	/// and the skeleton's bone order and inverses.
	#[test]
	fn skin_as_the_traced_rigs() {
		let Some(dir) = std::env::var_os("CC_POSE_TRACES") else { return };
		let path = std::path::Path::new(&dir).join("motion/ik.js/resolveIkRig.json");
		let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let bins = trace::Bins(doc.get("bins").and_then(Value::as_obj).unwrap_or(&[]).iter().cloned().collect());
		let started = std::time::Instant::now();
		let x_bot = build_rig_model_rig("x-bot-tpose", None).unwrap();
		let took = started.elapsed();
		let y_bot = build_rig_model_rig("y-bot-tpose", None).unwrap();
		// the model of a traced rig: the one whose hips stand where the traced rig's do (a rig value names no model)
		let hips = |r: &Rig| r.nodes.iter().find(|n| n.name == "mixamorigHips").map(|n| n.position);
		let mesh = |rig: &Rig, name: &str| rig.nodes.iter().find(|n| n.name == name).and_then(|n| n.mesh.clone());
		let (mut rigs, mut same, mut numbers, mut bits) = (0, 0, 0usize, 0usize);
		let mut differ: Vec<String> = Vec::new();
		for s in doc.get("samples").and_then(Value::as_arr).unwrap() {
			let source = s.get("source").and_then(Value::as_str).unwrap();
			let TVal::Arr(args) = trace::decode(s.get("args").unwrap(), &bins) else { panic!() };
			let Some(traced) = trace::rig_of(&args[0]) else { continue };
			rigs += 1;
			let built = if hips(&traced).is_some() && hips(&traced) == hips(&y_bot) { &y_bot } else { &x_bot };
			let mut first: Option<String> = None;
			for name in ["Figure_Surface", "Figure_Joints"] {
				let (Some(want), Some(got)) = (mesh(&traced, name), mesh(built, name)) else {
					first.get_or_insert(format!("{name}: missing"));
					continue;
				};
				let floats = |k: &str, a: &[f32], b: &[f32], first: &mut Option<String>, numbers: &mut usize, bits: &mut usize| {
					if a.len() != b.len() {
						first.get_or_insert(format!("{name}.{k}: count {} != {}", a.len(), b.len()));
						return;
					}
					*numbers += a.len();
					*bits += (0..a.len()).filter(|&i| a[i].to_bits() != b[i].to_bits()).count();
					if let Some(i) = (0..a.len()).find(|&i| !trace::near(a[i] as f64, b[i] as f64)) {
						first.get_or_insert(format!("{name}.{k}[{i}]: {} != {}", a[i], b[i]));
					}
				};
				floats("position", &want.position, &got.position, &mut first, &mut numbers, &mut bits);
				floats("skinIndex", &want.skin_index, &got.skin_index, &mut first, &mut numbers, &mut bits);
				floats("skinWeight", &want.skin_weight, &got.skin_weight, &mut first, &mut numbers, &mut bits);
				if want.index != got.index {
					first.get_or_insert(format!("{name}.index: {} != {}", want.index.len(), got.index.len()));
				}
				// the skeleton: bone names in order, the inverses of the bind
				let names = |r: &Rig, m: &MeshData| m.bones.iter().map(|b| r.nodes[*b].name.clone()).collect::<Vec<_>>();
				if names(&traced, &want) != names(built, &got) {
					first.get_or_insert(format!("{name}: skeleton bones differ"));
				}
				for (k, (a, b)) in want.bone_inverses.iter().zip(&got.bone_inverses).enumerate() {
					if let Some(i) = (0..16).find(|&i| !trace::near(a[i], b[i])) {
						first.get_or_insert(format!("{name}: bone inverse {k}[{i}] {} != {}", a[i], b[i]));
					}
				}
			}
			match first {
				None => same += 1,
				Some(d) => differ.push(format!("{source}: {d}")),
			}
		}
		println!("skin: {same} of {rigs} traced rigs the same ({numbers} numbers compared, {bits} not bit for bit); built in {took:?}");
		for d in &differ {
			println!("  differ: {d}");
		}
		assert!(rigs > 0 && same == rigs);
	}

	/// The skin of every look, both rigs, against the JS original's (notes skin-gen.mjs: rig-model.js buildRigModel(model,
	/// look) on node, an unknown look name included): per skinned mesh the name, the skeleton's bone names, and position,
	/// skinIndex, skinWeight number for number by the trace rule (and bit for bit counted).
	#[test]
	fn skin_of_every_look_as_the_js() {
		let Some(path) = std::env::var_os("CC_POSE_SKINS") else { return };
		let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let f32s = |v: &Value| -> Vec<f32> { trace::b64(v.as_str().unwrap()).chunks(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() };
		let u16s = |v: &Value| -> Vec<f32> { trace::b64(v.as_str().unwrap()).chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as f32).collect() };
		let (mut n, mut same, mut numbers, mut bits) = (0, 0, 0usize, 0usize);
		for c in doc.get("cases").and_then(Value::as_arr).unwrap() {
			let model = c.get("model").and_then(Value::as_str).unwrap();
			let look = c.get("look").and_then(Value::as_str).unwrap();
			n += 1;
			let t0 = std::time::Instant::now();
			let rig = build_rig_model_rig(model, Some(look)).unwrap();
			let ms = t0.elapsed().as_secs_f64() * 1e3;
			let got: Vec<(&str, &MeshData)> = rig.nodes.iter().filter_map(|n| n.mesh.as_ref().map(|m| (n.name.as_str(), m))).collect();
			let want = c.get("meshes").and_then(Value::as_arr).unwrap();
			let mut first: Option<String> = None;
			if got.len() != want.len() {
				first = Some(format!("{} meshes != {}", got.len(), want.len()));
			}
			for ((name, m), w) in got.iter().zip(want) {
				if Some(*name) != w.get("name").and_then(Value::as_str) {
					first.get_or_insert(format!("mesh name {name}"));
				}
				let bones: Vec<&str> = m.bones.iter().map(|b| rig.nodes[*b].name.as_str()).collect();
				let wb: Vec<&str> = w.get("bones").and_then(Value::as_arr).unwrap().iter().map(|b| b.as_str().unwrap()).collect();
				if bones != wb {
					first.get_or_insert(format!("{name}: bones differ"));
				}
				for (k, a, b) in [("position", &m.position, f32s(w.get("position").unwrap())), ("skinIndex", &m.skin_index, u16s(w.get("skinIndex").unwrap())), ("skinWeight", &m.skin_weight, f32s(w.get("skinWeight").unwrap()))] {
					if a.len() != b.len() {
						first.get_or_insert(format!("{name}.{k}: count {} != {}", a.len(), b.len()));
						continue;
					}
					numbers += a.len();
					bits += (0..a.len()).filter(|&i| a[i].to_bits() != b[i].to_bits()).count();
					if let Some(i) = (0..a.len()).find(|&i| !trace::near(a[i] as f64, b[i] as f64)) {
						first.get_or_insert(format!("{name}.{k}[{i}]: {} != {}", a[i], b[i]));
					}
				}
			}
			let js = c.get("ms").and_then(Value::as_f64).unwrap_or(0.0);
			match first {
				None => {
					same += 1;
					println!("  same: {model} {look} ({ms:.1} ms, JS {js:.1} ms)");
				}
				Some(d) => println!("  differ: {model} {look}: {d}"),
			}
		}
		println!("skins: {same} of {n} the same ({numbers} numbers, {bits} not bit for bit)");
		assert_eq!(same, n);
	}

	#[test]
	fn refusals() {
		assert_eq!(build_rig_model_rig("nope", None).unwrap_err(), "Could not load character model nope: no such rig");
		assert!(build_rig_model_rig("x-bot-tpose", Some("block")).is_ok());
		let rig = build_rig_model_rig("y-bot-tpose", None).unwrap();
		assert_eq!(rig.nodes[1].name, "mixamorigHips");
	}

	/// The lane's functions timed on the inputs notes bench.mjs gives the JS originals (run with --ignored).
	#[test]
	#[ignore]
	fn timing_against_the_js() {
		use super::super::{motion3_compiler_skeleton as sk, motion_fingers as f, motion_placement_keys as pk};
		fn time(label: &str, n: usize, mut run: impl FnMut(usize)) {
			for i in 0..n.min(3) {
				run(i);
			}
			let t0 = std::time::Instant::now();
			for i in 0..n {
				run(i);
			}
			println!("{label}\t{n}\t{:.2} us", t0.elapsed().as_secs_f64() * 1e6 / n as f64);
		}
		let t0 = std::time::Instant::now();
		let _ = build_rig_model_rig("x-bot-tpose", None).unwrap();
		println!("buildRigModel (first: the look built too)\t1\t{:.2} us", t0.elapsed().as_secs_f64() * 1e6);
		time("buildRigModel", 20, |_| {
			build_rig_model_rig("x-bot-tpose", None).unwrap();
		});
		let x_bot = sk::tval_of_json(&cc_doc::json::parse(cc_view::scene::rig_model::X_BOT_JSON).unwrap());
		time("createSkeleton", 200, |_| {
			sk::create_skeleton_typed(&x_bot);
		});
		let skel = sk::create_skeleton_typed(&x_bot);
		let quats: Vec<Option<[f64; 4]>> = cc_view::scene::rig_model::rig_data("x-bot-tpose").unwrap().local_quat.iter().map(|q| Some(*q)).collect();
		time("fk", 1000, |_| {
			sk::fk_typed(&skel, &quats, [0.0, 1.04, 0.015]);
		});
		let mut rig = build_rig_model_rig("x-bot-tpose", None).unwrap();
		poses::prime_bind_pose_rig(&mut rig);
		let pose = poses::pose_bones_of_json(cc_doc::json::parse(r#"{"lArm":[1.5632,0.1164,-0.2889],"rArm":[1.5632,-0.1164,0.2889],"lForeArm":[-0.0076,0.0003,-0.0874],"rForeArm":[-0.0076,-0.0003,0.0874]}"#).as_ref().unwrap());
		time("applyPose", 1000, |_| {
			poses::apply_pose_rig(&mut rig, Some(&pose));
		});
		let mut rigs: Vec<Rig> = (0..203)
			.map(|_| {
				let mut r = build_rig_model_rig("x-bot-tpose", None).unwrap();
				poses::prime_bind_pose_rig(&mut r);
				r
			})
			.collect();
		let mut fingers = Vec::new();
		time("resolveFingers (cold)", 200, |i| {
			fingers = f::resolve_fingers_rig(&mut rigs[i], &mut Vec::new(), &mut f::HingeCache::default());
		});
		let index = fingers.iter().find(|x| x.id == "leftIndex").unwrap().clone();
		let r = &rigs[199];
		time("fingerCurl", 10000, |_| {
			f::finger_curl_rig(r, &index);
		});
		let keys = cc_doc::json::Value::Arr((0..40).map(|i| cc_doc::json::parse(&format!(r#"{{"frame":{},"tracks":{{"placement":{{"p":{{"x":{i},"y":{},"z":{}}}}}}}}}"#, 40 - i, i * 10, -i)).unwrap()).collect());
		time("placementRows", 10000, |_| {
			pk::placement_rows_json(&keys);
		});
		let rows = pk::placement_rows_json(&keys);
		time("samplePlacement", 100000, |i| {
			pk::sample_placement_typed(&rows, (i % 400) as f64 / 10.0);
		});
	}
}

