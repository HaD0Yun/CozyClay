//! Port of `src/held-object-pose.js` (175 lines at 251d40bb), lane screen-scene: the pose math for editing an object
//! a compiled take draws (a hinged door, a carried cup): which record's track moves it, where it is drawn, and the
//! root poses a gizmo drag or turn writes back as a key. The gizmo itself and its key edits are screen-handles'
//! (held-object-edit.jsx); this is the math it calls.

use super::object_travel::{scene_object_travel_matrix_at, Track, Tracks};
use super::three_object::{self as t, Q, V3};
use cc_doc::json::Value;
use cc_doc::math;

fn frame_index(track: &Track, frame: f64) -> usize {
	let r = math::round(frame);
	let r = if r.is_nan() { 0.0 } else { r };
	r.min(track.frame_count as f64 - 1.0).max(0.0) as usize
}
fn lookup<'a>(objects: &'a [Value], id: &str) -> Option<&'a Value> {
	objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))
}

/// JS `trackedMoverOf(lookup, tracks, id)`: the record (itself or an ancestor) whose track moves it.
pub fn tracked_mover_of<'a>(objects: &[Value], tracks: &Tracks<'a>, id: &str) -> Option<(String, &'a Track)> {
	let mut seen: Vec<String> = Vec::new();
	let mut record = lookup(objects, id);
	while let Some(r) = record {
		let rid = r.get("id").and_then(Value::as_str).unwrap_or("").to_string();
		if seen.contains(&rid) {
			break;
		}
		seen.push(rid.clone());
		if r.get("attach").map_or(false, |a| !a.is_null() && a != &Value::Bool(false)) {
			return None;
		}
		if let Some(track) = tracks.get(&rid) {
			return Some((rid, track));
		}
		record = r.get("parent").and_then(Value::as_str).and_then(|p| lookup(objects, p));
	}
	None
}

/// JS `editKindAt(track, frame)`: "hinge" for a track with no hold channel (placedTake writes none).
pub fn edit_kind_at(track: Option<&Track>) -> Option<&'static str> {
	track.map(|_| "hinge")
}

/// JS `drawnPose(lookup, id, frame, take)`: the drawn centre and turn, or None when it does not travel.
pub fn drawn_pose(objects: &[Value], id: &str, frame: f64, tracks: &Tracks, frame_count: f64) -> Option<(V3, Q)> {
	let record = lookup(objects, id)?;
	let matrix = scene_object_travel_matrix_at(objects, id, frame, tracks, frame_count)?;
	let (_, q, _) = t::decompose(&matrix);
	let h = if record.get("renderer").and_then(Value::as_str) == Some("empty") { 0.0 } else { super::js::num_or(record.get("height"), 1.0) / 2.0 };
	Some((t::apply_m4([0.0, h, 0.0], &matrix), q))
}

/// JS `rootTrackPose(track, frame)`: the track's pos and quat at the frame.
pub fn root_track_pose(track: &Track, frame: f64) -> Option<(V3, Q)> {
	let f = frame_index(track, frame);
	let (p, q) = (track.pos.as_ref()?, track.quat.as_ref()?);
	Some(([p[f * 3] as f64, p[f * 3 + 1] as f64, p[f * 3 + 2] as f64], [q[f * 4] as f64, q[f * 4 + 1] as f64, q[f * 4 + 2] as f64, q[f * 4 + 3] as f64]))
}

/// Quaternion.setFromAxisAngle (axis normalised by the caller).
fn axis_angle(axis: V3, angle: f64) -> Q {
	let half = angle / 2.0;
	let s = math::sin(half);
	[axis[0] * s, axis[1] * s, axis[2] * s, math::cos(half)]
}

/// JS `movedRootPose(root, pivot, { travel, axis, degrees })`.
pub fn moved_root_pose(root: (V3, Q), pivot: V3, travel: Option<V3>, axis: Option<V3>, degrees: f64) -> (V3, Q) {
	let (mut pos, mut quat) = root;
	if let Some(axis) = axis {
		if degrees != 0.0 {
			let turn = axis_angle(t::normalize(axis), (degrees * math::PI) / 180.0);
			pos = t::add(t::apply_quat(t::sub(pos, pivot), turn), pivot);
			quat = t::q_normalize(t::q_mul(turn, quat));
		}
	}
	if let Some(tr) = travel {
		pos = t::add(pos, tr);
	}
	(pos, quat)
}

/// JS `hingedRootPose(root, centre, hinge, axis, degrees)`: `hinge` is (pivot, axis) when the record has one.
pub fn hinged_root_pose(root: (V3, Q), centre: V3, hinge: Option<(Option<V3>, Option<V3>)>, axis: V3, degrees: f64) -> (V3, Q) {
	let hinge_axis = t::normalize(hinge.and_then(|h| h.1).unwrap_or([0.0, 1.0, 0.0]));
	let pivot = hinge.and_then(|h| h.0).unwrap_or(centre);
	moved_root_pose(root, pivot, None, Some(hinge_axis), degrees * t::dot(t::normalize(axis), hinge_axis))
}

fn snap(value: f64, step: f64) -> f64 {
	if step != 0.0 {
		math::round(value / step) * step
	} else {
		value
	}
}

/// JS `dragTravel(delta, axes, step)`.
pub fn drag_travel(delta: V3, axes: &[V3], step: f64) -> V3 {
	let mut travel = [0.0; 3];
	for axis in axes {
		travel = t::add_scaled(travel, *axis, snap(t::dot(delta, *axis), step));
	}
	travel
}

/// JS `dragTurn(degrees, step)`.
pub fn drag_turn(degrees: f64, step: f64) -> f64 {
	snap(degrees, step)
}

/// JS `keyObjectArgs(characterId, objectId, frame, pose, { hinge })`.
pub fn key_object_args(character_id: &str, object_id: &str, frame: f64, pose: (V3, Q), hinge: bool) -> Value {
	let round = |v: f64| math::round(v * 1e4) / 1e4;
	let mut fields = vec![("characterId", Value::str(character_id)), ("objectId", Value::str(object_id)), ("frame", Value::Num(math::round(frame).max(0.0)))];
	if !hinge {
		fields.push(("pos", Value::Arr(pose.0.iter().map(|v| Value::Num(round(*v))).collect())));
	}
	fields.push(("rot", Value::Arr(t::q_normalize(pose.1).iter().map(|v| Value::Num(round(*v))).collect())));
	Value::obj(fields)
}

/// JS `tipTrail(lookup, id, mover, take, keyFrames)`: only a held track has one, and placedTake writes no hold.
pub fn tip_trail(_objects: &[Value], _id: &str, _mover: Option<&Track>) -> Option<(Vec<V3>, Vec<V3>)> {
	None
}
