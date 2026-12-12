//! Port of `src/domains/motion/pose-keys.js` (47 lines at 7ce50923), lane pose-domain: Pose mode's keying for the
//! motion domain (the Sequencer key bar): the rig as it plays at a frame, K over the whole body with where the
//! character stands, and the placement track.
#![allow(clippy::all)]
use super::domains_motion::{js, MotionDomain, Motion, PResult, Receipt, ProtocolError, PLACEMENT_TRACK};
use crate::trace::{self, Call, Res, TVal};

/// poseRig(id, rig, resolved, state, take, at): the take (or the stage pose) at the frame, then the IK keys.
pub fn pose_rig(d: &mut MotionDomain, id: &str, rig: &TVal, resolved: &TVal, state: &TVal, take: Option<&TVal>, at: f64) {
	d.lanes.rest_fingers(resolved.get("fkJoints"));
	match take {
		Some(take) => d.host.play_take_frame(id, take, at.min(take.get("frames").num() - 1.0)),
		None => {
			let rows = d.host.cast_rows();
			let character = js::arr(&rows).iter().find(|e| e.get("id").str() == id).cloned().unwrap_or(TVal::Undef);
			d.lanes.restore_bind_positions(rig);
			let pose = if character.get("pose").is_nullish() { d.lanes.default_pose() } else { character.get("pose").clone() };
			d.lanes.apply_pose(rig, &js::spread(&d.host.rest_bones(), pose.get("bones")));
			let root_y = character.get("pose").get("rootY");
			d.lanes.apply_hips_offset(rig, if root_y.is_nullish() { 0.0 } else { root_y.num() });
		}
	}
	d.lanes.ik_evaluate(resolved.get("chains"), state, at, resolved.get("fkJoints"), if take.is_some() { 6.0 } else { 0.0 });
}

/// poseRigAt(id, at): the character's rig posed as it plays at the frame (Fill reads keyed frames), or None.
pub fn pose_rig_at(d: &mut MotionDomain, id: &str, at: f64) -> Option<TVal> {
	let rig = d.rig_for(id)?;
	let resolved = d.lanes.resolve_ik_rig(&rig);
	let state = d.host.ik_states().iter().find(|(k, _)| k == id).map(|(_, s)| s.clone())?;
	if !resolved.truthy() {
		return None;
	}
	let take = d.visible_motion(id);
	pose_rig(d, id, &rig, &resolved, &state, take.as_deref(), at);
	Some(rig)
}

/// keyAll(id, at, placement): Pose mode's K: every part of the body as it stands at the playhead, plus where the
/// character stands, as one ik.setKey.
pub fn key_all(m: &mut Motion, id: &str, at: f64, placement: &TVal) -> PResult<Receipt> {
	let d = &mut m.domain;
	let rig = d.rig_for(id);
	let resolved = rig.as_ref().map(|r| d.lanes.resolve_ik_rig(r)).unwrap_or(TVal::Null);
	if !resolved.truthy() {
		return Err(ProtocolError::new("TARGET_NOT_READY", "The character rig is not loaded."));
	}
	let mut tracked = TVal::Set(Vec::new());
	for (k, _) in js::map_entries(resolved.get("chains")).iter().chain(js::map_entries(resolved.get("fkJoints"))) {
		js::set_add(&mut tracked, k.clone());
	}
	let mut scratch = js::with(&d.lanes.create_ik_state(), vec![("tracked", tracked)]);
	d.lanes.ik_bake_keyframe(resolved.get("chains"), &mut scratch, at, resolved.get("fkJoints"));
	let encoded = d.lanes.encode_motion_keys(scratch.get("keys"));
	let keyed = js::or(encoded.at(0).get("tracks"), TVal::Obj(Vec::new()));
	let tracks = js::with(&keyed, vec![(PLACEMENT_TRACK, d.lanes.placement_track_key(placement))]);
	m.run("ik.setKey", &js::obj(vec![("characterId", js::s(id)), ("frame", js::n(at)), ("tracks", tracks)]))
}

/// setPlacementKey(id, at, placement): the placement track's key ({ x, rot, z } as p = (x, rot, z)).
pub fn set_placement_key(d: &mut MotionDomain, id: &str, at: f64, placement: &TVal) -> PResult<()> {
	let p = TVal::V3([placement.get("x").num(), placement.get("rot").num(), placement.get("z").num()]);
	d.edit_keys(id, |_, state| {
		if let TVal::Obj(f) = state {
			if !f.iter().any(|(k, _)| k == "keys") {
				f.push(("keys".to_string(), TVal::Map(Vec::new())));
			}
			let keys = &mut f.iter_mut().find(|(k, _)| k == "keys").unwrap().1;
			if !js::map_has(keys, &js::n(at)) {
				js::map_set(keys, js::n(at), TVal::Map(Vec::new()));
			}
			let entry = js::map_get_mut(keys, &js::n(at)).unwrap();
			js::map_set(entry, js::s(PLACEMENT_TRACK), js::obj(vec![("q", TVal::Null), ("p", p)]));
		}
		Ok(())
	})
}

/// The functions createPoseKeys answers (the JS's closures; here the functions above).
pub const POSE_KEYS_API: &[&str] = &["poseRig", "poseRigAt", "keyAll", "setPlacementKey"];

/// createPoseKeys(ports) on a recorded call: its functions.
pub fn create_pose_keys(_ports: &TVal) -> TVal {
	TVal::Obj(POSE_KEYS_API.iter().map(|n| (n.to_string(), TVal::Fn(n.to_string()))).collect())
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("createPoseKeys", |c: &mut Call| -> Res<TVal> { Ok(create_pose_keys(c.arg(0))) })];
