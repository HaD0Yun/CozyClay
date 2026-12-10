//! The rest of the motion domain's page operations on the kernel (lane pose-rest): what the Studio page still ran on
//! the JS motion domain (src/domains/motion.js useMotion) after Pose mode's drags moved to the kernel.
//!
//! - The finger panel (panels/FingerPanel.jsx through shell/pose-controls.js): `ikSolve("finger", id, { curl })` and
//!   a fingertip's reach, on the live rig's fingers (motion/fingers.js solveFingerGesture, pose-rig's typed port), then
//!   `ikDragEnd()`.
//! - Auto Pose's hand-over (poser/ui/poser-controller.js `write`, deleted with the three.js handles):
//!   `ikSolve("poser", null, touch => { bridge.write(bones); for (id of POSER_KEY_TRACKS) touch(id) })`, then
//!   `ikDragEnd()`. The bones are the poser's answer (`{ name, quaternion, position }`, parent-relative locals); a bone
//!   is found as rig-bridge.js finds it (motion/find-bone.js findBone).
//! - The range pin panel (range-pin-panel.jsx): `applyRangePinDraft(draft)`, `previewRangePinDraft(draft)`,
//!   `deleteRangePin(pinId)`.
//! - The timeline's key move (motion/timeline.jsx onIkKeyframeMove): `ikMoveKeyframe(from, to)`.
//!
//! Each runs as the kernel's `pose` method in its drag form (`drag.solves` and `drag.after`), on the Editor of
//! `super::session`; what the domain told the user (`appContext.notify`) comes back in the receipt's `told` as
//! [en, ko, zh] (zh null where the JS gives none: the page's own table answers it, as locale.js ko() does).
use super::rigs::with_live;
use crate::m::domains_motion::js;
use crate::m::motion_fingers::{self, Gesture};
use crate::m::poser_ui_rig_bridge::{find_bone_in, WrittenBone};
use crate::trace::TVal;
use crate::types::V3;
use cc_doc::json::Value;
use std::cell::RefCell;

thread_local! {
	/// The [en, ko, zh] of every text the domain picked with `ko` since the last clear (DocHost answers en).
	static PICKED: RefCell<Vec<(String, String, Option<String>)>> = const { RefCell::new(Vec::new()) };
	/// What the domain told the user (`appContext.notify`) since the last clear, as [en, ko, zh].
	static NOTIFIED: RefCell<Vec<(String, String, Option<String>)>> = const { RefCell::new(Vec::new()) };
}

/// locale.js ko(en, ko, zh) on a page in English (the kernel's receipts are English), remembering the other two for
/// a text that is then told.
pub fn pick(en: &str, ko: &str, zh: Option<&str>) -> String {
	PICKED.with(|p| p.borrow_mut().push((en.to_string(), ko.to_string(), zh.map(str::to_string))));
	en.to_string()
}

/// `appContext.notify(text)`: kept with its Korean and Chinese where the text was picked with `pick`.
pub fn notify(text: &str) {
	let found = PICKED.with(|p| p.borrow().iter().rev().find(|(en, ..)| en == text).cloned());
	NOTIFIED.with(|n| n.borrow_mut().push(found.unwrap_or_else(|| (text.to_string(), text.to_string(), Some(text.to_string())))));
}

/// Forgets what was picked and told (a new action, or Pose mode just opened: its own toast is not the edit's).
pub fn clear() {
	PICKED.with(|p| p.borrow_mut().clear());
	NOTIFIED.with(|n| n.borrow_mut().clear());
}

/// What was told since the last clear, as the receipt's `told` rows.
pub fn notified() -> Vec<Value> {
	NOTIFIED.with(|n| n.borrow().iter().map(|(en, ko, zh)| Value::Arr(vec![Value::str(en), Value::str(ko), zh.as_deref().map(Value::str).unwrap_or(Value::Null)])).collect())
}

// ---- fingers on the live rig ----

/// motion/fingers.js fingersOf(fkJoints) of a live rig's FK joint handles: its fingers by id (handles), in the order
/// resolveFingers found them; a value-form Map goes to the value port.
pub fn fingers_of(fk_joints: &TVal) -> TVal {
	let Some(id) = super::rigs::id_of(fk_joints) else {
		return crate::m::motion_fingers::fingers_of(fk_joints);
	};
	with_live(&id, |l| TVal::Map(l.fingers_handles(&id))).unwrap_or(TVal::Map(Vec::new()))
}

/// motion/fingers.js solveFingerGesture(finger, target, touch) on the live rig: `{ curl }` bends the whole finger,
/// a point is the fingertip's reach; every joint of the finger is then touched (keyed on the drag's end).
pub fn solve_finger_gesture(finger: &TVal, target: &TVal, touch: &mut dyn FnMut(&str)) -> TVal {
	let (Some(id), TVal::Str(finger_id)) = (super::rigs::id_of(finger), finger.get("id")) else { return TVal::Undef };
	let gesture = match target {
		TVal::V3(p) => Gesture::Reach(*p),
		t => match t.get("curl") {
			TVal::Num(c) => Gesture::Curl(*c),
			_ => Gesture::Reach(point(t)),
		},
	};
	let mut tracks: Vec<String> = Vec::new();
	with_live(&id, |l| {
		let found = l.finger(finger_id).cloned();
		// the touches run after the solve, as the JS's loop does, outside the rig host's borrow
		motion_fingers::solve_finger_gesture_rig(&mut l.rig, found.as_ref(), gesture, &mut |t: &str| tracks.push(t.to_string()));
	});
	for t in &tracks {
		touch(t);
	}
	TVal::Undef
}

fn point(v: &TVal) -> V3 {
	match v {
		TVal::Arr(a) if a.len() == 3 => [a[0].num(), a[1].num(), a[2].num()],
		_ => [v.get("x").num(), v.get("y").num(), v.get("z").num()],
	}
}

// ---- Auto Pose's write ----

/// rig-bridge.js write(list) on character `id`'s live rig: each named bone (motion/find-bone.js findBone) takes the
/// quaternion and position; a name the rig lacks is skipped; then the world matrices follow (refresh).
pub fn write_bones(id: &str, list: &[WrittenBone]) {
	with_live(id, |l| {
		for w in list {
			let Some(b) = find_bone_in(&l.rig, &w.name) else { continue };
			l.rig.nodes[b].quaternion = w.quaternion;
			l.rig.nodes[b].position = w.position;
		}
		crate::m::poses::update_all(&mut l.rig);
	});
}

/// The poser's answer as the page hands it: `[{ name, quaternion: [x, y, z, w], position: [x, y, z] }]`.
pub fn bones_of(v: &Value) -> Option<Vec<WrittenBone>> {
	let nums = |v: Option<&Value>, n: usize| -> Option<Vec<f64>> {
		let a = v?.as_arr()?;
		(a.len() == n).then(|| a.iter().map(|x| x.as_f64()).collect::<Option<Vec<_>>>())?
	};
	v.as_arr()?
		.iter()
		.map(|b| {
			let q = nums(b.get("quaternion"), 4)?;
			let p = nums(b.get("position"), 3)?;
			Some(WrittenBone { name: b.get("name")?.as_str()?.to_string(), quaternion: [q[0], q[1], q[2], q[3]], position: [p[0], p[1], p[2]] })
		})
		.collect()
}

pub fn bones_value(list: &[WrittenBone]) -> Value {
	let arr = |a: &[f64]| Value::Arr(a.iter().map(|x| Value::Num(*x)).collect());
	Value::Arr(list.iter().map(|b| Value::obj(vec![("name", Value::str(&b.name)), ("quaternion", arr(&b.quaternion)), ("position", arr(&b.position))])).collect())
}

// ---- the panels' controls ----

/// A press of a panel after the drag (in `drag.after`, beside the key bar's): the range pin panel's Apply, preview and
/// delete, the timeline's key move.
#[derive(Clone, Debug, PartialEq)]
pub enum Control {
	/// `{ rangePin: draft }`: applyRangePinDraft(draft).
	RangePin(Value),
	/// `{ rangePinPreview: draft }`: previewRangePinDraft(draft); the preview comes back in the receipt.
	RangePinPreview(Value),
	/// `{ removePin: pinId }`: deleteRangePin(pinId).
	RemovePin(String),
	/// `{ moveKey: [from, to] }`: ikMoveKeyframe(from, to).
	MoveKey(f64, f64),
	/// `{ addKey: true }` or `{ deleteKey: frame }`: the Full-Body lane's + key and key delete (md-timeline).
	Timeline(super::md_timeline::TimelineKey),
	/// `{ fixKey: ... }`, `{ mergeFix: ... }`, `{ fillSpec: ... }`: the fix rows, Merge and Fill's hand-over (tr-ik).
	Fix(super::fix_rows::FixPress),
}

impl Control {
	pub fn from_value(v: &Value) -> Option<Control> {
		if let Some(t) = super::md_timeline::TimelineKey::from_value(v) {
			return Some(Control::Timeline(t));
		}
		if let Some(f) = super::fix_rows::FixPress::from_value(v) {
			return Some(Control::Fix(f));
		}
		if let Some(d) = v.get("rangePin") {
			return Some(Control::RangePin(d.clone()));
		}
		if let Some(d) = v.get("rangePinPreview") {
			return Some(Control::RangePinPreview(d.clone()));
		}
		if let Some(id) = v.get("removePin").and_then(Value::as_str) {
			return Some(Control::RemovePin(id.to_string()));
		}
		let m = v.get("moveKey")?.as_arr()?;
		Some(Control::MoveKey(m.first()?.as_f64()?, m.get(1)?.as_f64()?))
	}
	pub fn to_value(&self) -> Value {
		match self {
			Control::RangePin(d) => Value::obj(vec![("rangePin", d.clone())]),
			Control::RangePinPreview(d) => Value::obj(vec![("rangePinPreview", d.clone())]),
			Control::RemovePin(id) => Value::obj(vec![("removePin", Value::str(id))]),
			Control::MoveKey(a, b) => Value::obj(vec![("moveKey", Value::Arr(vec![Value::Num(*a), Value::Num(*b)]))]),
			Control::Timeline(t) => t.to_value(),
			Control::Fix(f) => f.to_value(),
		}
	}
	/// Whether the control needs Pose mode open (the range pin panel lives in Pose mode; a key moves on the timeline
	/// in any mode).
	pub fn needs_pose_mode(&self) -> bool {
		match self {
			Control::Timeline(t) => t.needs_pose_mode(),
			Control::Fix(f) => f.needs_pose_mode(),
			_ => !matches!(self, Control::MoveKey(..)),
		}
	}
	/// Runs the control on the motion domain's controller.
	pub fn run(&self, m: &mut crate::m::domains_motion::Motion) -> crate::m::domains_motion::PResult<()> {
		match self {
			Control::RangePin(d) => m.apply_range_pin_draft(&js::from_json(d)),
			Control::RangePinPreview(d) => m.preview_range_pin_draft(&js::from_json(d)),
			Control::RemovePin(id) => m.delete_range_pin(id)?,
			Control::MoveKey(from, to) => {
				m.ik_move_keyframe(*from, *to)?;
			}
			Control::Timeline(t) => t.run(m)?,
			Control::Fix(f) => f.run(m)?,
		}
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn controls_and_bones_read_as_the_page_sends_them() {
		let v = |s: &str| cc_doc::json::parse(s).unwrap();
		assert_eq!(Control::from_value(&v(r#"{"moveKey":[3,7]}"#)), Some(Control::MoveKey(3.0, 7.0)));
		assert_eq!(Control::from_value(&v(r#"{"removePin":"pin-a"}"#)), Some(Control::RemovePin("pin-a".into())));
		assert!(matches!(Control::from_value(&v(r#"{"rangePin":{"track":"leftFoot"}}"#)), Some(Control::RangePin(_))));
		assert_eq!(Control::from_value(&v(r#"{"other":1}"#)), None);
		assert!(!Control::MoveKey(1.0, 2.0).needs_pose_mode());
		let bones = bones_of(&v(r#"[{"name":"Hips","quaternion":[0,0,0,1],"position":[0,94.8,0]}]"#)).unwrap();
		assert_eq!(bones[0].name, "Hips");
		assert_eq!(bones_of(&bones_value(&bones)).unwrap(), bones);
		assert!(bones_of(&v(r#"[{"name":"Hips","quaternion":[0,0,1],"position":[0,0,0]}]"#)).is_none());
	}

	#[test]
	fn a_told_text_keeps_the_languages_it_was_picked_in() {
		clear();
		let en = pick("Deleted leftFoot pin", "leftFoot 고정을 삭제했어요", None);
		notify(&en);
		notify("Key at frame 3");
		let told = notified();
		assert_eq!(told[0], Value::Arr(vec![Value::str("Deleted leftFoot pin"), Value::str("leftFoot 고정을 삭제했어요"), Value::Null]));
		assert_eq!(told[1], Value::Arr(vec![Value::str("Key at frame 3"); 3]));
		clear();
	}
}
