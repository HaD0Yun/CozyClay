//! Replay a take on the original file's bones, including on export threads
//! which have never seen the editor's rig registration commands.
use crate::v3::rigs::{posted::ensure_rig, retarget::{retarget_plan, retarget_pose, Plan}};
use cc_doc::{math, Value};
use cc_pose::m::{motion3_compiler_skeleton::{fk_typed, Skeleton}, pose_entry::is_imported_model};
use cc_view::scene::{character_playback::{invalidate_rig, Take}, character_rig::{Player, Pose}};
use std::{cell::RefCell, collections::VecDeque, rc::Rc, sync::Arc};

struct Actor {
	model: String,
	sk: Arc<Skeleton>,
	plan: Plan,
	top: usize,
	bind: Vec<(String, [f64; 3], [f64; 4])>,
}

fn vector<const N: usize>(value: &Value) -> Option<[f64; N]> {
	let array = value.as_arr()?;
	if array.len() != N { return None; }
	let mut out = [0.0; N];
	for (v, x) in out.iter_mut().zip(array) {
		*v = x.as_f64().filter(|n| n.is_finite())?;
	}
	Some(out)
}

impl Actor {
	fn read(model: &str, rig: &Value, import: &Value) -> Option<Self> {
		rig.get("bones")?.as_arr()?;
		rig.get("landmarks")?.as_obj()?;
		import.get("assetId")?.as_str()?;
		let raw = import.get("raw")?;
		let bones = raw.get("bones")?.as_arr()?;
		let sources = import.get("sources")?.as_arr()?;
		if sources.len() != bones.len() || bones.is_empty() { return None; }
		let mut bind = Vec::with_capacity(bones.len());
		for (bone, source) in bones.iter().zip(sources) {
			bind.push((source.as_str()?.to_owned(), vector(bone.get("localPos")?)?, vector(bone.get("localQuat")?)?));
		}
		let report = import.get("report")?;
		report.get("retarget")?.get("Hips")?.as_obj()?;
		report.get("axes")?.as_arr()?;
		let sk = ensure_rig(model, rig).ok()??;
		let plan = retarget_plan(raw, report, &sk).ok()?;
		if !plan.b.iter().flatten().chain(&plan.shift).all(|x| x.is_finite()) { return None; }
		let top = plan.parent.iter().position(|p| *p < 0)?;
		Some(Self { model: model.to_owned(), sk, plan, top, bind })
	}
}

impl Player for Actor {
	fn sample(&self, clip: Option<&Take>, frame: f64) -> Pose {
		let Plan { b, k, shift, .. } = &self.plan;
		// Rows of the source-to-canonical rotation, stored column-major in the scene.
		let canonical = [
			b[0][0] * k, b[1][0] * k, b[2][0] * k, 0.0,
			b[0][1] * k, b[1][1] * k, b[2][1] * k, 0.0,
			b[0][2] * k, b[1][2] * k, b[2][2] * k, 0.0,
			shift[0], shift[1], shift[2], 1.0,
		];
		let mut joints = self.bind.clone();
		if let Some(take) = clip.filter(|t| t.rig == self.model && t.frame_count > 0) {
			let f = (math::round(frame) as usize).min(take.frame_count - 1);
			let quats: Vec<_> = self.sk.names.iter().map(|name| {
				let bone = take.bones.iter().position(|n| n == name)?;
				let i = (f * take.bones.len() + bone) * 4;
				Some([0, 1, 2, 3].map(|k| take.rot[i + k] as f64))
			}).collect();
			let hips = [0, 1, 2].map(|k| take.hips[f * 3 + k] as f64);
			let pose = retarget_pose(&self.plan, &fk_typed(&self.sk, &quats, hips));
			for ((_, _, q), posed) in joints.iter_mut().zip(pose.quats) {
				if let Some(local) = posed { *q = local; }
			}
			joints[pose.hips_bone].1 = pose.hips_position;
		}
		Pose { top: self.top, canonical, joints }
	}
}

// Only the adapted skeleton and its import record define the plan. A move,
// tint change or another actor using this same model can reuse it.
struct Cached {
	rig: Value,
	import: Value,
	actor: Rc<Actor>,
}

thread_local! {
	static RECENT: RefCell<VecDeque<Cached>> = const { RefCell::new(VecDeque::new()) };
}

pub(super) fn prepare(entry: &Value) -> Option<Rc<dyn Player>> {
	let model = entry.get("model")?.as_str()?;
	if !is_imported_model(model) { return None; }
	let rig = entry.get("adaptedRig")?;
	let import = entry.get("rigImport")?;
	if let Some(hit) = RECENT.with(|cache| {
		let mut cache = cache.borrow_mut();
		let index = cache.iter().position(|c| c.actor.model == model)?;
		let hit = cache.remove(index)?;
		if hit.rig != *rig || hit.import != *import { return None; }
		let actor = hit.actor.clone();
		cache.push_front(hit);
		Some(actor)
	}) { return Some(hit); }
	let actor = Rc::new(Actor::read(model, rig, import)?);
	invalidate_rig(model);
	RECENT.with(|cache| {
		let mut cache = cache.borrow_mut();
		cache.push_front(Cached { rig: rig.clone(), import: import.clone(), actor: actor.clone() });
		cache.truncate(12);
	});
	Some(actor)
}
