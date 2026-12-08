//! Rig characters: the rig model's skeleton.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/rig-model.js 160` (buildRigModel: the bones of the rig JSON, `mixamorig` names, a Skeleton bound at the bind
//!   pose with the root at scale 1); the rig's skinned meshes are not drawn by any launch (skin.jsx hides them under
//!   the look), so only the skeleton is ported (PORT-PICTURE.md "Not ported")
//! - the rig JSON `src/motion3/rigs/{x,y}-bot-tpose.json` (bones: name, parent, localPos, localQuat; centimetres)
//!
//! Measured by: the Bone nodes of every dump (each bone's place under its parent: the rig's rest offset) and the
//! boneMatrices of the skinned meshes (the dump's bone world matrices times the bind inverses).
use crate::looks::{compose, decompose, m_invert, m_mul, IDENTITY, M4, Q, V3};
use crate::measure::{same_num, CaseResult};
use cc_doc::json::{self, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

const X_BOT: &str = include_str!("../../../../../src/motion3/rigs/x-bot-tpose.json");
const Y_BOT: &str = include_str!("../../../../../src/motion3/rigs/y-bot-tpose.json");
/// rig-model.js PREFIX: bone names carry it, as saved takes and poses name them.
pub const PREFIX: &str = "mixamorig";

/// The skeleton of a rig model: bone names, parents, bind (rest) local matrices.
#[derive(Debug, Clone)]
pub struct Skeleton {
	pub names: Vec<String>,
	pub parents: Vec<Option<usize>>,
	pub rest: Vec<crate::frame::Mat4>,
	/// the rig JSON's own names (without the prefix)
	pub raw_names: Vec<String>,
	/// localPos (cm) and localQuat per bone
	pub local_pos: Vec<V3>,
	pub local_quat: Vec<Q>,
	/// rest local matrices in doubles
	pub rest_local: Vec<M4>,
	/// bind world matrices (cm, the model's root at the origin and scale 1), and their inverses (Skeleton.boneInverses)
	pub bind_world: Vec<M4>,
	pub bone_inverses: Vec<M4>,
}

fn parse(model: &str) -> Result<Skeleton, String> {
	let text = match model {
		"x-bot-tpose" => X_BOT,
		"y-bot-tpose" => Y_BOT,
		_ => return Err(format!("Could not load character model {model}: no such rig")),
	};
	let v = json::parse(text).map_err(|e| e.message)?;
	let bones = v.get("bones").and_then(Value::as_arr).ok_or("rig JSON without bones")?;
	let nums = |x: Option<&Value>| -> Vec<f64> { x.and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default() };
	let raw_names: Vec<String> = bones.iter().map(|b| b.get("name").and_then(Value::as_str).unwrap_or("").to_string()).collect();
	let parents: Vec<Option<usize>> = bones.iter().map(|b| b.get("parent").and_then(Value::as_f64).filter(|p| *p >= 0.0).map(|p| p as usize)).collect();
	let local_pos: Vec<V3> = bones.iter().map(|b| { let p = nums(b.get("localPos")); [p[0], p[1], p[2]] }).collect();
	let local_quat: Vec<Q> = bones.iter().map(|b| { let q = nums(b.get("localQuat")); [q[0], q[1], q[2], q[3]] }).collect();
	let rest_local: Vec<M4> = (0..bones.len()).map(|i| compose(local_pos[i], local_quat[i], [1.0; 3])).collect();
	// root.updateMatrixWorld(true) with the root group at the origin: parents come before children in the rig JSON
	let mut bind_world = vec![IDENTITY; bones.len()];
	for i in 0..bones.len() {
		bind_world[i] = match parents[i] {
			Some(p) => m_mul(&bind_world[p], &rest_local[i]),
			None => m_mul(&IDENTITY, &rest_local[i]),
		};
	}
	let bone_inverses = bind_world.iter().map(m_invert).collect();
	Ok(Skeleton {
		names: raw_names.iter().map(|n| format!("{PREFIX}{n}")).collect(),
		parents,
		rest: rest_local.iter().map(|m| m.map(|x| x as f32)).collect(),
		raw_names,
		local_pos,
		local_quat,
		rest_local,
		bind_world,
		bone_inverses,
	})
}

/// The skeleton of `model` ("x-bot-tpose", "y-bot-tpose"); the JS's words for another model.
pub fn skeleton(model: &str) -> Result<Skeleton, String> {
	static CACHE: OnceLock<[Result<Skeleton, String>; 2]> = OnceLock::new();
	let c = CACHE.get_or_init(|| [parse("x-bot-tpose"), parse("y-bot-tpose")]);
	match model {
		"x-bot-tpose" => c[0].clone(),
		"y-bot-tpose" => c[1].clone(),
		_ => parse(model),
	}
}

/// A rig character of a dump: the skinned meshes' skeleton bones by node id (rig JSON order), and the ids of the
/// character's look root and rig root.
pub struct DumpRig {
	pub owner: String,
	/// node ids of the skeleton's bones, rig JSON order
	pub bones: Vec<u32>,
	/// node index (into the dump's nodes) of each node id
	pub skinned: Vec<usize>,
}

/// The rig characters of a dump (one per skeleton: the first skinned mesh of each owner).
pub fn dump_rigs(dump: &crate::trace::Dump) -> Vec<DumpRig> {
	let mut out: Vec<DumpRig> = vec![];
	for (i, n) in dump.nodes.iter().enumerate() {
		if n.kind != "SkinnedMesh" {
			continue;
		}
		let Some(skin) = &n.skin else { continue };
		let bones: Vec<u32> = crate::trace::nums(skin.get("bones")).iter().map(|&x| x as u32).collect();
		let owner = match &n.owner {
			crate::trace::Owner::Character(v) => v.as_str().map(String::from).unwrap_or_else(|| v.to_json()),
			_ => String::new(),
		};
		match out.iter_mut().find(|r| r.bones == bones) {
			Some(r) => r.skinned.push(i),
			None => out.push(DumpRig { owner, bones, skinned: vec![i] }),
		}
	}
	out
}

/// The dump's nodes by id.
pub fn by_id(dump: &crate::trace::Dump) -> HashMap<u32, usize> {
	dump.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect()
}

/// What a dump's bone is under its parent: parentWorld^-1 * world, decomposed.
pub fn local_of(dump: &crate::trace::Dump, ids: &HashMap<u32, usize>, node: usize) -> (V3, Q, V3) {
	let n = &dump.nodes[node];
	let parent = n.parent.and_then(|p| ids.get(&p)).map(|&p| dump.nodes[p].matrix_world).unwrap_or(IDENTITY);
	decompose(&m_mul(&m_invert(&parent), &n.matrix_world))
}

/// Every capture of the run, read by `workers` threads, each answering a list of results.
pub fn each_capture(inputs: &crate::cases::Inputs, f: &(dyn Fn(&crate::trace::Capture) -> Vec<CaseResult> + Sync)) -> Vec<CaseResult> {
	let all = inputs.captures();
	let workers = 4usize;
	let chunks: Vec<Vec<(String, String)>> = (0..workers).map(|w| all.iter().skip(w).step_by(workers).cloned().collect()).collect();
	let mut results: Vec<(String, Vec<CaseResult>)> = std::thread::scope(|s| {
		let handles: Vec<_> = chunks
			.iter()
			.map(|chunk| {
				s.spawn(move || {
					chunk
						.iter()
						.map(|(doc, name)| {
							let r = match inputs.capture(doc, name) {
								Ok(c) => f(&c),
								Err(e) => vec![CaseResult::differs(format!("{doc}/{name}"), e)],
							};
							(format!("{doc}/{name}"), r)
						})
						.collect::<Vec<_>>()
				})
			})
			.collect();
		handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
	});
	results.sort_by(|a, b| a.0.cmp(&b.0));
	results.into_iter().flat_map(|(_, r)| r).collect()
}

/// The module against the JS original's records: per rig character of every dump, (a) each bone's place under its
/// parent is the rig's rest offset (localPos; the Hips may move: playback places it) and the bone order and parents are
/// the rig's, (b) the skinned meshes' boneMatrices are the dump's bone world matrices times the bind inverses.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let sk = match skeleton("x-bot-tpose") {
		Ok(s) => s,
		Err(e) => return vec![CaseResult::differs("rig", e)],
	};
	each_capture(inputs, &|cap| {
		let Some(dump) = &cap.dump else { return vec![] };
		let ids = by_id(dump);
		let mut out = vec![];
		for rig in dump_rigs(dump) {
			let label = format!("{}/{} {}", cap.doc, cap.name, rig.owner);
			if rig.bones.len() != sk.names.len() {
				out.push(CaseResult::differs(label, format!("{} bones vs {}", rig.bones.len(), sk.names.len())));
				continue;
			}
			// (a) bones at rest under their parents
			let mut why = None;
			for (i, id) in rig.bones.iter().enumerate() {
				let Some(&node) = ids.get(id) else {
					why = Some(format!("bone {i}: no node"));
					break;
				};
				let n = &dump.nodes[node];
				if n.kind != "Bone" {
					why = Some(format!("bone {i}: a {}", n.kind));
					break;
				}
				if let Some(p) = sk.parents[i] {
					if n.parent != Some(rig.bones[p]) {
						why = Some(format!("bone {i} ({}): parent", sk.raw_names[i]));
						break;
					}
					let (pos, _, _) = local_of(dump, &ids, node);
					let scale_ = 1.0;
					if let Some(k) = (0..3).find(|&k| (pos[k] - sk.local_pos[i][k] * scale_).abs() > 1e-5 * 1f64.max(sk.local_pos[i][k].abs())) {
						why = Some(format!("bone {i} ({}): offset[{k}] {} vs {}", sk.raw_names[i], pos[k], sk.local_pos[i][k]));
						break;
					}
				}
			}
			// (b) boneMatrices
			if why.is_none() {
				for &sm in &rig.skinned {
					let skin = dump.nodes[sm].skin.as_ref().unwrap();
					let Some(blob) = skin.get("boneMatrices").and_then(crate::trace::Blob::from) else {
						why = Some("no boneMatrices".into());
						break;
					};
					let js = match blob.values(&cap.run) {
						Ok(v) => v,
						Err(e) => {
							why = Some(format!("boneMatrices: {e}"));
							break;
						}
					};
					for (i, id) in rig.bones.iter().enumerate() {
						let world = dump.nodes[ids[id]].matrix_world;
						let ours = m_mul(&world, &sk.bone_inverses[i]);
						if let Some(k) = (0..16).find(|&k| !same_num(js[i * 16 + k], ours[k] as f32 as f64)) {
							why = Some(format!("boneMatrices bone {i} [{k}] {} vs {}", js[i * 16 + k], ours[k]));
							break;
						}
					}
					if why.is_some() {
						break;
					}
				}
			}
			out.push(match why {
				None => CaseResult::same(label),
				Some(w) => CaseResult::differs(label, w),
			});
		}
		out
	})
}
