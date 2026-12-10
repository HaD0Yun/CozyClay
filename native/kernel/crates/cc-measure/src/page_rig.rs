//! A rig character's bounds as the Studio page measures them (`src/App.jsx` `studioBounds`, the branch of a rig
//! character), on the viewport session's cast instead of the three.js picture rig: the character's rig (crate cc-pose
//! `buildRigModel`: the bones and the two skinned meshes cut from the look) posed as the page poses its clone, the box
//! of the skinned vertices (`Box3.setFromObject(rig, true)`), the bones' world points and the pairs that join them.
//!
//! The JS clones the mounted rig as it stands at the playhead (its place, and its pose when it has no take), plays the
//! take's frame at the asked frame over it, and moves the result by the difference between the asked row and the
//! stored one (`delta`). Ported as it is: a character with no take is measured in the pose it has at the playhead
//! whatever frame is asked (rules 1, 2: nothing added). Not ported: the IK correction layer (`ikEvaluate` over
//! `target.ikState`), which cc-view's posing has no reader for either (stage_characters.rs).

use cc_doc::json::Value;
use cc_doc::math;
use cc_pose::types::{NodeKind, Rig};
use cc_view::scene::stage_characters::{character_views, posed_rig};
use cc_view::scene::three_object::{self as t, M4, V3};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
	/// Rig models already cut, by model and look.
	static RIGS: RefCell<HashMap<(String, String), Rc<Option<Rig>>>> = RefCell::new(HashMap::new());
}

fn rig_of(model: &str, look: &str) -> Rc<Option<Rig>> {
	let key = (model.to_string(), look.to_string());
	if let Some(r) = RIGS.with(|c| c.borrow().get(&key).cloned()) {
		return r;
	}
	let rig = Rc::new(std::panic::catch_unwind(|| cc_pose::m::rig_model::build_rig_model_rig(model, Some(look)).ok()).ok().flatten());
	RIGS.with(|c| c.borrow_mut().insert(key, rig.clone()));
	rig
}

fn num(v: Option<&Value>) -> Option<f64> {
	match v {
		None | Some(Value::Null) => None,
		Some(Value::Num(n)) => Some(*n),
		Some(_) => Some(f64::NAN),
	}
}

/// App.jsx `transform(c)`: the row's place, its turn about y and its body scale.
fn transform(c: &Value) -> M4 {
	let half = num(c.get("rot")).unwrap_or(0.0) * math::PI / 180.0 / 2.0;
	// Quaternion.setFromAxisAngle((0, 1, 0), angle)
	let s = math::sin(half);
	let q = [0.0 * s, 1.0 * s, 0.0 * s, math::cos(half)];
	let scale = cc_view::scene::figure::body_scale(c);
	t::compose([num(c.get("x")).unwrap_or(f64::NAN), num(c.get("y")).unwrap_or(0.0), num(c.get("z")).unwrap_or(f64::NAN)], q, [scale; 3])
}

fn xyz(p: V3) -> Value {
	Value::obj(vec![("x", Value::Num(p[0])), ("y", Value::Num(p[1])), ("z", Value::Num(p[2]))])
}

/// `studioBounds({ entity, frame })` of a rig character over the cast of `stage` with the playhead at `playhead`:
/// `{ min, max, points, bones }`, or None where the page has no rig to measure (a hidden character, a model with no
/// rig: the page then answers TARGET_NOT_READY). `look`: the look the page cuts its rigs from (`FIGURE ?? "block"`).
pub fn rig_bounds(stage: &Value, playhead: u32, entity: &Value, frame: f64, look: &str) -> Option<Value> {
	let cast = cc_view::scene::figure::opened_cast(stage);
	let id = entity.get("id");
	let original = cast.iter().find(|c| c.get("id") == id).or_else(|| cast.iter().find(|c| c.get("model") == entity.get("model")))?;
	let original_id = original.get("id").and_then(Value::as_str).unwrap_or("");
	// the rig as the page has it mounted: placed and posed at the playhead
	let views = character_views(&cast, playhead as f64);
	let view = views.into_iter().find(|v| v.pick_id == original_id)?;
	if view.model == "proxy-figure" || cc_view::scene::rig_model::rig_data(&view.model).is_none() {
		return None;
	}
	// the clone: the take's frame at the asked frame, else the pose it holds now
	let at = if view.clip.is_some() { frame } else { playhead as f64 };
	let posed = posed_rig(&view, at, &t::IDENTITY)?;
	let model_world = t::mul(&posed.group_world, &t::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.01 * view.scale; 3]));
	let rig = rig_of(&view.model, look);
	let rig = rig.as_ref().as_ref()?;
	let delta = t::mul(&transform(entity), &t::invert(&transform(original)));
	// Box3.setFromObject(rig, true): every skinned vertex where its bones put it (SkinnedMesh.getVertexPosition, then
	// matrixWorld; the attached bind's bindMatrixInverse is the inverse of the mesh's world)
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for node in &rig.nodes {
		if node.kind != NodeKind::SkinnedMesh {
			continue;
		}
		let Some(mesh) = &node.mesh else { continue };
		let mesh_world = t::mul(&model_world, &t::compose(node.position, node.quaternion, node.scale));
		let bind = mesh.bind_matrix.unwrap_or(t::IDENTITY);
		let bind_inverse = t::invert(&mesh_world);
		// skeleton.bones[j] is the rig JSON's bone j (rig_model.rs), as posed_rig's worlds are indexed
		let bone_matrices: Vec<M4> = (0..mesh.bones.len()).map(|j| t::mul(&posed.worlds[j], &mesh.bone_inverses[j])).collect();
		for k in 0..mesh.position.len() / 3 {
			let v = [mesh.position[3 * k] as f64, mesh.position[3 * k + 1] as f64, mesh.position[3 * k + 2] as f64];
			let base = t::apply_m4(v, &bind);
			let mut acc = [0.0; 3];
			for i in 0..4 {
				let w = mesh.skin_weight[4 * k + i] as f64;
				if w != 0.0 {
					let p = t::apply_m4(base, &bone_matrices[mesh.skin_index[4 * k + i] as usize]);
					acc = [acc[0] + p[0] * w, acc[1] + p[1] * w, acc[2] + p[2] * w];
				}
			}
			let world = t::apply_m4(t::apply_m4(acc, &bind_inverse), &mesh_world);
			for a in 0..3 {
				min[a] = min[a].min(world[a]);
				max[a] = max[a].max(world[a]);
			}
		}
	}
	// Box3.applyMatrix4(delta): the eight corners (an empty box stays empty)
	let (min, max) = if max[0] < min[0] || max[1] < min[1] || max[2] < min[2] {
		(min, max)
	} else {
		let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		for c in 0..8 {
			let p = [if c & 4 == 0 { min[0] } else { max[0] }, if c & 2 == 0 { min[1] } else { max[1] }, if c & 1 == 0 { min[2] } else { max[2] }];
			let q = t::apply_m4(p, &delta);
			for a in 0..3 {
				lo[a] = lo[a].min(q[a]);
				hi[a] = hi[a].max(q[a]);
			}
		}
		(lo, hi)
	};
	// the bones in the rig's traverse order, their world points, and [parent, child] where the parent is a bone
	let data = cc_view::scene::rig_model::rig_data(&view.model)?;
	let order = cc_view::scene::rig_model::build_rig_model(&view.model)?.order;
	let mut index = vec![usize::MAX; data.names.len()];
	let mut points = Vec::new();
	for &b in &order {
		let w = &posed.worlds[b];
		index[b] = points.len();
		points.push(xyz(t::apply_m4([w[12], w[13], w[14]], &delta)));
	}
	let bones: Vec<Value> = order.iter().filter(|&&b| data.parent[b] >= 0).map(|&b| Value::Arr(vec![Value::Num(index[data.parent[b] as usize] as f64), Value::Num(index[b] as f64)])).collect();
	Some(Value::obj(vec![("min", xyz(min)), ("max", xyz(max)), ("points", Value::Arr(points)), ("bones", Value::Arr(bones))]))
}

/// stage-attach-frames.js `attachFrameMatrix(rigs[character], bone)` of the rig as the page has it mounted (placed
/// and posed at the playhead), or None where the page has no rig for the character.
pub fn attach_frame(stage: &Value, playhead: u32, character: &str, bone: Option<&str>) -> Option<M4> {
	attach_frame_carried(stage, None, playhead, character, bone)
}

/// `attach_frame` of the rig as the page mounts it in the whole `scene` (lane page-math): a character grouped under
/// a scene object rides that object's ObjectCarrier at the playhead (`stage_characters::carriers_at`), whose matrix
/// the bone's matrixWorld carries in the page.
pub fn attach_frame_in(scene: &Value, playhead: u32, character: &str, bone: Option<&str>) -> Option<M4> {
	let stage = scene.get("stage").cloned().unwrap_or(Value::Null);
	attach_frame_carried(&stage, Some(scene), playhead, character, bone)
}

fn attach_frame_carried(stage: &Value, scene: Option<&Value>, playhead: u32, character: &str, bone: Option<&str>) -> Option<M4> {
	let cast = cc_view::scene::figure::opened_cast(stage);
	let views = character_views(&cast, playhead as f64);
	let view = views.into_iter().find(|v| v.pick_id == character)?;
	if view.model == "proxy-figure" || cc_view::scene::rig_model::rig_data(&view.model).is_none() {
		return None;
	}
	let carrier = scene.map_or(t::IDENTITY, |s| cc_view::scene::stage_characters::carriers_at(s, std::slice::from_ref(&view), playhead as f64)[0]);
	let posed = posed_rig(&view, playhead as f64, &carrier)?;
	cc_view::scene::stage_attach_frames::attach_frame_matrix(&posed, bone)
}
