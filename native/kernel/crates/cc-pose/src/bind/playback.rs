//! Pose playback for ordinary draws and exported frames. A viewport does not
//! have to open Pose mode to play an authored character. Keep the live editor's
//! rig, targets and undo state separate from these read-only samples.
use crate::m::domains_motion::{js, IK_CORRECTION_BLEND_FRAMES};
use crate::m::domains_motion_motion_intent_codec::decode_motion_keys;
use crate::m::motion_placement_keys::{placement_rows_json, sample_placement_typed, PlacementRow};
use crate::m::{motion_ik, poses, rig_model};
use crate::types::{IkRig, IkState, NodeKind, Rig};
use cc_doc::json::Value;
use cc_view::scene::{rig_model::RigModel, root_path, stage_characters};
use std::cell::RefCell;
use std::rc::Rc;

struct Keys {
	source: Value,
	state: IkState,
	placements: Vec<PlacementRow>,
}

struct Player {
	rig: Rig,
	ik: IkRig,
	/// View bone index to pose rig node. The latter also contains groups and meshes.
	bones: Vec<(usize, usize)>,
}

thread_local! {
	static KEYS: RefCell<Vec<Rc<Keys>>> = const { RefCell::new(Vec::new()) };
	static PLAYERS: RefCell<Vec<(&'static cc_view::scene::rig_model::RigData, Player)>> = const { RefCell::new(Vec::new()) };
}

/// Each render thread installs its own callbacks. No scene dependency from
/// cc-view back to the editor or a shared mutable editor across sessions.
pub fn bind() {
	root_path::set_saved_placement(placement);
	stage_characters::set_pose_layer(Some(apply));
}

fn keys(entry: &Value) -> Option<Rc<Keys>> {
	let source = entry.path(&["ikEdits", "keys"])?;
	if source.as_arr()?.is_empty() {
		return None;
	}
	KEYS.with(|cache| {
		let mut cache = cache.borrow_mut();
		if let Some(index) = cache.iter().position(|k| k.source == *source) {
			let hit = cache.remove(index);
			cache.push(hit.clone());
			return Some(hit);
		}
		let decoded = decode_motion_keys(&js::from_json(source));
		let mut state = IkState { keys: motion_ik::ik_keys_of(&decoded), ..Default::default() };
		for (_, tracks) in &state.keys {
			for (track, _) in tracks {
				if track != "placement" && !state.tracked.contains(track) {
					state.tracked.push(track.clone());
				}
			}
		}
		let keys = Rc::new(Keys { source: source.clone(), state, placements: placement_rows_json(source) });
		if cache.len() >= 12 {
			cache.remove(0);
		}
		cache.push(keys.clone());
		Some(keys)
	})
}

fn placement(entry: &Value, frame: f64) -> Option<(f64, f64, f64)> {
	let p = sample_placement_typed(&keys(entry)?.placements, frame)?;
	(p.x.is_finite() && p.z.is_finite() && p.rot.is_finite()).then_some((p.x, p.z, p.rot))
}

impl Player {
	fn new(model: &RigModel) -> Option<Self> {
		let mut rig = rig_model::build_rig_model_rig(&model.data.model, None).ok()?;
		poses::prime_bind_pose_rig(&mut rig);
		let (ik, _) = super::rigs::tracks(&mut rig, &mut Default::default(), &mut Default::default());
		let bones = model.bone_names.iter().enumerate().filter_map(|(i, name)| {
			let node = rig.nodes.iter().position(|n| n.kind == NodeKind::Bone && n.name == *name)?;
			Some((i, node))
		}).collect();
		Some(Self { rig, ik: ik?, bones })
	}

	fn sample(&mut self, model: &mut RigModel, state: &IkState, frame: f64, blend: f64) {
		// Always start from this frame's clip or rest pose, even on a backwards seek.
		for &(i, node) in &self.bones {
			self.rig.nodes[node].position = model.position[i];
			self.rig.nodes[node].quaternion = model.quaternion[i];
		}
		motion_ik::ik_evaluate(&mut self.rig, &self.ik.chains, state, frame, &self.ik.fk_joints, blend, false, &mut Default::default());
		for &(i, node) in &self.bones {
			model.position[i] = self.rig.nodes[node].position;
			model.quaternion[i] = self.rig.nodes[node].quaternion;
		}
	}
}

pub fn apply(entry: &Value, frame: f64, model: &mut RigModel) {
	let Some(keys) = keys(entry) else { return };
	if keys.state.tracked.is_empty() {
		return;
	}
	let blend = if entry.get("motionTake").is_some_and(|t| !t.is_null()) { IK_CORRECTION_BLEND_FRAMES } else { 0.0 };
	PLAYERS.with(|players| {
		let mut players = players.borrow_mut();
		let index = match players.iter().position(|(data, _)| std::ptr::eq(*data, model.data)) {
			Some(i) => i,
			None => {
				let Some(player) = Player::new(model) else { return };
				if players.len() >= 8 {
					players.remove(0);
				}
				players.push((model.data, player));
				players.len() - 1
			}
		};
		players[index].1.sample(model, &keys.state, frame, blend);
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn pose_and_placement_play_without_a_live_editor() {
		bind();
		let entry = cc_doc::json::parse(r#"{"id":"a","model":"y-bot-tpose","x":0,"y":0,"z":0,"rot":0,
			"ikEdits":{"keys":[
				{"frame":0,"tracks":{"hips":{"q":[{"x":0,"y":0,"z":0,"w":1}]},"placement":{"p":{"x":1,"y":170,"z":2}}}},
				{"frame":60,"tracks":{"hips":{"q":[{"x":0,"y":0,"z":0.6,"w":0.8}]},"placement":{"p":{"x":5,"y":-170,"z":0}}}}
			]}}"#).unwrap();
		let sample = |frame| {
			let views = stage_characters::character_views(std::slice::from_ref(&entry), frame);
			let posed = stage_characters::pose_cast(&views, frame).remove(0).unwrap();
			let hips = posed.rig.data.names.iter().position(|name| name == "Hips").unwrap();
			(views[0].position, views[0].rot, posed.rig.quaternion[hips])
		};
		let end = sample(60.0);
		let mid = sample(30.0);
		let start = sample(0.0);
		assert_eq!(mid.0, [3.0, 0.0, 1.0]);
		assert_eq!(mid.1, 180.0);
		assert!((start.2[2]).abs() < 1e-8);
		assert!((end.2[2] - 0.6).abs() < 1e-8);
		assert!((mid.2[2] - 0.1_f64.sqrt()).abs() < 1e-8);
		assert_eq!(sample(30.0), mid);
		let held = sample(90.0);
		assert_eq!((held.0, held.2), (end.0, end.2));
		assert_eq!((held.1 - end.1).rem_euclid(360.0), 0.0);
	}
}
