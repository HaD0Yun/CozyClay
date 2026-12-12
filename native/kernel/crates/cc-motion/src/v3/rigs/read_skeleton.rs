//! Port of `native/kernel/crates/cc-motion/rigs/read-skeleton.js`. A loaded character's skeleton as adapt.rs's raw ({ model, units, bones:
//! [{ name, parent, localPos, localQuat [x, y, z, w] }] }), read from a loaded scene's node tree (the page lists the
//! loaded file's nodes: name, parent, position, quaternion, scale, whether it is a joint) or from a glTF file's JSON
//! (glTF 2.0 nodes: translation, rotation or a matrix, children; the joints of a skin).
//!   Joints: the bones (the page's list) or the skin's joints (glTF skins[skin ?? 0].joints; every node without a mesh or
//!   camera when the file has no skin). A node between two joints that is not one (a helper group) is folded into the
//!   lower joint's local transform. Nodes above the top joint (a scene, an armature) are not: raw lives in the top
//!   joint's parent space, which is the space a player writes the top joint's position in.
//!   Scale is not read: a joint whose scale is not 1 is listed in `scaled`.
//!   Units: opts.units, else read from the skeleton's size in its own numbers: 10 or more is centimetres (an armature
//!   scaled 0.01 holds cm bones), less is metres (adapt.rs refuses a stature outside 0.1 to 10 m, so the two never meet).
//!   VRM: a humanoid mapping (glTF extensions VRMC_vrm 1.0 or VRM 0.x; for a loaded scene the humanoid { humanBone:
//!   bone name }) renames each mapped joint to its humanoid name, so adapt_rig(raw, "vrm") maps every one of them;
//!   `sources` keeps each raw bone's own node name for the player.
use crate::v3::val::{arr, fields, integer, nums, stringify, strs, text, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, mat_from_quat, mul, quat_from_mat, Q4, V};

const CM_FROM: f64 = 10.0;

/// One node of a tree: its name, its parent node (-1 none), its translation and rotation, whether it is a joint, and
/// whether its scale is not 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
	pub name: String,
	pub parent: i64,
	pub t: V,
	pub q: Q4,
	pub joint: bool,
	pub scaled: bool,
}

/// What a read answers: { raw, unitsDetected, extent, template, sources, scaled }.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
	pub raw: Value,
	pub units_detected: bool,
	pub extent: f64,
	pub template: Option<String>,
	pub sources: Vec<String>,
	pub scaled: Vec<String>,
}

impl Read {
	pub fn to_value(&self) -> Value {
		Value::obj(vec![
			("raw", self.raw.clone()),
			("unitsDetected", Value::Bool(self.units_detected)),
			("extent", Value::Num(self.extent)),
			("template", self.template.as_ref().map(Value::str).unwrap_or(Value::Null)),
			("sources", strs(&self.sources)),
			("scaled", strs(&self.scaled)),
		])
	}
}

/// The read's options: { units?, model? }.
#[derive(Clone, Debug, Default)]
pub struct Opts {
	pub units: Option<Value>,
	pub model: Option<String>,
}

fn norm4(q: Q4) -> Q4 {
	let l = m::hypot_of(&q);
	let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	q.map(|v| v / l)
}

/// One raw bone (localPos, localQuat) as the walk below holds it.
struct Bone {
	name: String,
	parent: i64,
	local_pos: V,
	local_quat: Q4,
}

/// The largest side of the joints' bounding box, in the skeleton's own numbers.
fn size_of(bones: &[Bone]) -> f64 {
	let n = bones.len();
	let mut p: Vec<Option<V>> = vec![None; n];
	let mut r = vec![[[0.0; 3]; 3]; n];
	let mut lo = [f64::INFINITY; 3];
	let mut hi = [f64::NEG_INFINITY; 3];
	fn visit(i: usize, bones: &[Bone], p: &mut Vec<Option<V>>, r: &mut Vec<[[f64; 3]; 3]>, lo: &mut V, hi: &mut V) {
		if p[i].is_some() {
			return;
		}
		let b = &bones[i];
		let l = mat_from_quat(b.local_quat);
		if b.parent < 0 {
			p[i] = Some(b.local_pos);
			r[i] = l;
		} else {
			let pi = b.parent as usize;
			visit(pi, bones, p, r, lo, hi);
			p[i] = Some(add(p[pi].unwrap(), apply(&r[pi], b.local_pos)));
			r[i] = mul(&r[pi], &l);
		}
		let v = p[i].unwrap();
		for k in 0..3 {
			lo[k] = lo[k].min(v[k]);
			hi[k] = hi[k].max(v[k]);
		}
	}
	for i in 0..n {
		visit(i, bones, &mut p, &mut r, &mut lo, &mut hi);
	}
	if n == 0 {
		0.0
	} else {
		crate::v3::val::max_of((0..3).map(|k| hi[k] - lo[k]))
	}
}

/// `rawOf(nodes, humanoid, opts)`: raw bones from a node tree; humanoid = (node index, humanoid name) in written order.
pub fn raw_of(nodes: &[Node], humanoid: &[(usize, String)], opts: &Opts) -> Result<Read, String> {
	let joints: Vec<usize> = (0..nodes.len()).filter(|i| nodes[*i].joint).collect();
	let at = |i: usize| joints.iter().position(|j| *j == i);
	let bones: Vec<Bone> = joints
		.iter()
		.map(|&i| {
			let mut r = mat_from_quat(norm4(nodes[i].q));
			let mut t = nodes[i].t;
			let mut p = nodes[i].parent;
			// fold non-joint nodes up to the joint above; none above: the top joint's own transform alone
			let mut between = Vec::new();
			while p >= 0 && !nodes[p as usize].joint {
				between.push(p as usize);
				p = nodes[p as usize].parent;
			}
			if p >= 0 {
				for mm in between {
					let rm = mat_from_quat(norm4(nodes[mm].q));
					t = add(nodes[mm].t, apply(&rm, t));
					r = mul(&rm, &r);
				}
			}
			let name = humanoid.iter().find(|(k, _)| *k == i).map(|(_, n)| n.clone()).unwrap_or_else(|| nodes[i].name.clone());
			Bone { name, parent: if p >= 0 { at(p as usize).map(|x| x as i64).unwrap_or(-1) } else { -1 }, local_pos: t, local_quat: quat_from_mat(&r) }
		})
		.collect();
	let extent = size_of(&bones);
	let units = match &opts.units {
		Some(u) => u.clone(),
		None => Value::str(if extent >= CM_FROM { "cm" } else { "m" }),
	};
	if units.as_str() != Some("cm") && units.as_str() != Some("m") {
		return Err(format!("readSkeleton: units must be \"cm\" or \"m\", got {}", stringify(Some(&units))));
	}
	let mut raw = Vec::new();
	if let Some(model) = opts.model.as_ref().filter(|s| !s.is_empty()) {
		raw.push(("model", Value::str(model)));
	}
	raw.push(("units", units));
	raw.push((
		"bones",
		Value::Arr(bones.iter().map(|b| Value::obj(vec![("name", Value::str(&b.name)), ("parent", Value::Num(b.parent as f64)), ("localPos", arr(&b.local_pos)), ("localQuat", arr(&b.local_quat))])).collect()),
	));
	Ok(Read {
		raw: Value::obj(raw),
		units_detected: opts.units.is_none(),
		extent,
		template: (!humanoid.is_empty()).then(|| "vrm".to_string()),
		sources: joints.iter().map(|i| nodes[*i].name.clone()).collect(),
		scaled: joints.iter().filter(|i| nodes[**i].scaled).map(|i| nodes[*i].name.clone()).collect(),
	})
}

/// `readThreeSkeleton(root, opts)` past the walk of the loaded scene: the page lists its nodes in walk order (each
/// { name, parent, position [3], quaternion [4], scale [3], joint }) and the humanoid { humanBone: bone name }; the
/// first joint of that name takes the humanoid name.
pub fn read_node_skeleton(list: &Value, humanoid: Option<&Value>, opts: &Opts) -> Result<Read, String> {
	let nodes: Vec<Node> = list
		.as_arr()
		.unwrap_or(&[])
		.iter()
		.map(|n| {
			let s = vec3(n.get("scale"));
			let q = nums(n.get("quaternion"));
			Node {
				name: n.get("name").map(|v| if v.is_null() { String::new() } else { text(Some(v)) }).unwrap_or_default(),
				parent: n.get("parent").and_then(Value::as_f64).unwrap_or(-1.0) as i64,
				t: vec3(n.get("position")).unwrap_or([0.0; 3]),
				q: [0, 1, 2, 3].map(|i| q.get(i).copied().unwrap_or(f64::NAN)),
				joint: n.get("joint").and_then(Value::as_bool).unwrap_or(false),
				scaled: s.is_some_and(|s| (s[0] - 1.0).abs().max((s[1] - 1.0).abs()).max((s[2] - 1.0).abs()) > 1e-6),
			}
		})
		.collect();
	let mut map: Vec<(usize, String)> = Vec::new();
	for (bone, name) in fields(humanoid) {
		let name = text(Some(name));
		if let Some(i) = nodes.iter().position(|n| n.joint && n.name == name) {
			match map.iter_mut().find(|(k, _)| *k == i) {
				Some(e) => e.1 = bone.clone(),
				None => map.push((i, bone.clone())),
			}
		}
	}
	raw_of(&nodes, &map, opts)
}

/// A glTF node's translation, rotation and scale (a matrix: column-major, its scale taken out of the columns).
fn trs(node: &Value) -> (V, Q4, V) {
	let Some(mm) = node.get("matrix").filter(|v| crate::v3::val::truthy(Some(v))) else {
		let q = node.get("rotation").map(|v| nums(Some(v))).unwrap_or_else(|| vec![0.0, 0.0, 0.0, 1.0]);
		return (vec3(node.get("translation")).unwrap_or([0.0; 3]), [0, 1, 2, 3].map(|i| q.get(i).copied().unwrap_or(f64::NAN)), vec3(node.get("scale")).unwrap_or([1.0; 3]));
	};
	let mv = nums(Some(mm));
	let g = |i: usize| mv.get(i).copied().unwrap_or(f64::NAN);
	let c = [0, 4, 8].map(|o| [g(o), g(o + 1), g(o + 2)]);
	let s = c.map(|v| m::hypot3(v[0], v[1], v[2]));
	let u = [0, 1, 2].map(|k| c[k].map(|x| x / s[k]));
	(
		[g(12), g(13), g(14)],
		quat_from_mat(&[0, 1, 2].map(|r| [u[0][r], u[1][r], u[2][r]])),
		s,
	)
}

/// VRM humanoid of a glTF JSON: (node index, humanoid bone name) (VRM 1.0 VRMC_vrm, else VRM 0.x).
fn vrm_humanoid(json: &Value) -> Vec<(usize, String)> {
	let one = json.path(&["extensions", "VRMC_vrm", "humanoid", "humanBones"]).filter(|v| crate::v3::val::truthy(Some(v)));
	let zero = json.path(&["extensions", "VRM", "humanoid", "humanBones"]);
	// [node, bone]: a node that is an integer and a bone that is a string
	let pairs: Vec<(Option<&Value>, Option<String>)> = match (one, zero) {
		(Some(one), _) => fields(Some(one)).iter().map(|(bone, v)| (v.get("node"), Some(bone.clone()))).collect(),
		(None, Some(Value::Arr(zero))) => zero.iter().map(|v| (v.get("node"), v.get("bone").and_then(Value::as_str).map(str::to_string))).collect(),
		_ => Vec::new(),
	};
	let mut out: Vec<(usize, String)> = Vec::new();
	for (node, bone) in pairs {
		let (true, Some(bone)) = (integer(node), bone) else { continue };
		let node = node.and_then(Value::as_f64).unwrap_or(-1.0);
		if node < 0.0 {
			continue;
		}
		let node = node as usize;
		match out.iter_mut().find(|(k, _)| *k == node) {
			Some(e) => e.1 = bone,
			None => out.push((node, bone)),
		}
	}
	out
}

/// `readGltfSkeleton(json, { units?, model?, skin? })`: a glTF 2.0 file's JSON (a .gltf, or a .glb's JSON chunk).
pub fn read_gltf_skeleton(json: &Value, opts: &Opts, skin: Option<usize>) -> Result<Read, String> {
	let list = match json.get("nodes") {
		Some(Value::Arr(l)) if !l.is_empty() => l,
		_ => return Err("readGltfSkeleton: the glTF has no nodes".to_string()),
	};
	let mut parent = vec![-1i64; list.len()];
	for (i, n) in list.iter().enumerate() {
		for c in nums(n.get("children")) {
			if c >= 0.0 && (c as usize) < parent.len() {
				parent[c as usize] = i as i64;
			}
		}
	}
	let skin = json.get("skins").and_then(Value::as_arr).and_then(|s| s.get(skin.unwrap_or(0)));
	let humanoid = vrm_humanoid(json);
	let mut joints: Vec<usize> = match skin.and_then(|s| s.get("joints")).filter(|j| !j.is_null()) {
		Some(j) => nums(Some(j)).into_iter().map(|x| x as usize).collect(),
		None => (0..list.len()).filter(|i| list[*i].get("mesh").is_none() && list[*i].get("camera").is_none()).collect(),
	};
	joints.extend(humanoid.iter().map(|(k, _)| *k));
	let nodes: Vec<Node> = list
		.iter()
		.enumerate()
		.map(|(i, n)| {
			let (t, q, s) = trs(n);
			Node {
				name: match n.get("name") {
					Some(v) if !v.is_null() => text(Some(v)),
					_ => format!("node{i}"),
				},
				parent: parent[i],
				t,
				q,
				joint: joints.contains(&i),
				scaled: s.iter().any(|v| (v - 1.0).abs() > 1e-6),
			}
		})
		.collect();
	raw_of(&nodes, &humanoid, opts)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_helper_node_folds_into_the_joint_below() {
		let gltf = cc_doc::json::parse(
			r#"{"nodes":[{"name":"Armature","children":[1]},{"name":"Hips","translation":[0,100,0],"children":[2]},{"name":"helper","translation":[0,10,0],"children":[3]},{"name":"Spine","translation":[0,5,0]}],
			"skins":[{"joints":[1,3]}]}"#,
		)
		.unwrap();
		let read = read_gltf_skeleton(&gltf, &Opts::default(), None).unwrap();
		assert_eq!(read.sources, ["Hips", "Spine"]);
		assert_eq!(read.extent, 15.0);
		assert!(read.units_detected);
		let bones = read.raw.get("bones").and_then(Value::as_arr).unwrap();
		assert_eq!(read.raw.get("units").and_then(Value::as_str), Some("cm"));
		assert_eq!(bones[1].get("localPos"), Some(&arr(&[0.0, 15.0, 0.0])));
		assert_eq!(bones[1].get("parent").and_then(Value::as_f64), Some(0.0));
		assert_eq!(bones[0].get("parent").and_then(Value::as_f64), Some(-1.0));
	}

	#[test]
	fn vrm_names_and_bad_units() {
		let gltf = cc_doc::json::parse(r#"{"nodes":[{"name":"J_Bip_C_Hips","translation":[0,1,0],"mesh":0}],"extensions":{"VRMC_vrm":{"humanoid":{"humanBones":{"hips":{"node":0}}}}}}"#).unwrap();
		let read = read_gltf_skeleton(&gltf, &Opts::default(), None).unwrap();
		assert_eq!(read.template.as_deref(), Some("vrm"));
		assert_eq!(read.raw.get("bones").and_then(Value::as_arr).unwrap()[0].get("name").and_then(Value::as_str), Some("hips"));
		assert_eq!(read.sources, ["J_Bip_C_Hips"]);
		let opts = Opts { units: Some(Value::str("in")), model: None };
		assert_eq!(read_gltf_skeleton(&gltf, &opts, None).unwrap_err(), "readSkeleton: units must be \"cm\" or \"m\", got \"in\"");
		assert_eq!(read_gltf_skeleton(&Value::obj(Vec::<(String, Value)>::new()), &Opts::default(), None).unwrap_err(), "readGltfSkeleton: the glTF has no nodes");
	}

	#[test]
	fn a_node_list_reads_its_scale_and_humanoid() {
		let list = cc_doc::json::parse(r#"[{"name":"root","parent":-1,"position":[0,0,0],"quaternion":[0,0,0,1],"scale":[1,1,1],"joint":false},{"name":"hip","parent":0,"position":[0,0.9,0],"quaternion":[0,0,0,2],"scale":[1,1.1,1],"joint":true}]"#).unwrap();
		let humanoid = cc_doc::json::parse(r#"{"hips":"hip"}"#).unwrap();
		let read = read_node_skeleton(&list, Some(&humanoid), &Opts::default()).unwrap();
		assert_eq!(read.scaled, ["hip"]);
		assert_eq!(read.raw.get("units").and_then(Value::as_str), Some("m"));
		assert_eq!(read.raw.get("bones").and_then(Value::as_arr).unwrap()[0].get("localQuat"), Some(&arr(&[0.0, 0.0, 0.0, 1.0])));
	}
}
