//! `pose { action, args, active?, frame? }` and its gesture form `pose { gesture: "begin" | "update" | "commit" |
//! "cancel", ... }` (CONTRACT.md, "The pose method"): one motion bus action of the Studio's pose and IK editing
//! (ik.setKey, ik.removeKey, ik.clearKeys, ik.moveKey, ik.applyPose, motion.rangePin.apply / remove, motion.cut,
//! setSegmentSpeed, removeSegment, trim, resetTiming, motion.clear, and the character.*IkKey actions) run by cc-pose
//! on the session's document. The answer carries the JS's receipt; a changed document is one transaction labelled
//! with the action id, so `tx undo` and `tx redo` step it like every kernel edit. A gesture (a drag) runs its updates
//! on the document it began from and commits the last one as one transaction. A Pose mode drag (`drag`: the handle
//! solves the viewport's Pose mode made, the drag's end, Apply range, the key bar's K or Breakdown after it) runs in
//! either form in place of `action` (page-pose). `fillSpec: true` (with `frameCount`, the timeline's length) answers
//! Pose mode's Fill hand-over in the receipt's output, `{ spec, frames, keyed }` (motion/pose-fill.js poseKeysSpec), and
//! edits nothing.
use std::cell::RefCell;
use std::collections::HashMap;

use cc_doc::{Document, ErrorCode, KernelError, KernelResult, Store, Value};
use cc_pose::bind::session::{self, RunOptions};

/// An open gesture: the revision and document it began from, the last update's document and its label.
struct Gesture {
	revision: u64,
	base: Value,
	pending: Option<(String, Value)>,
}

thread_local! {
	/// Open gestures by session store (one per session at most).
	static GESTURES: RefCell<HashMap<usize, Gesture>> = RefCell::new(HashMap::new());
}

fn invalid(message: &str, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}

fn options(params: &Value) -> KernelResult<RunOptions> {
	let active = match params.get("active") {
		None | Some(Value::Null) => None,
		Some(Value::Str(s)) => Some(s.clone()),
		Some(_) => return Err(invalid("\"active\" is a character id", "$.params.active")),
	};
	let frame = match params.get("frame") {
		None | Some(Value::Null) => 0.0,
		Some(v) => v.as_finite().ok_or_else(|| invalid("\"frame\" is a frame number", "$.params.frame"))?,
	};
	Ok(RunOptions { active, frame })
}

/// A Pose mode drag (`drag`: its handle solves, the drag's end, Apply range, the key bar's presses after it).
fn drag_of(params: &Value) -> KernelResult<Option<session::Drag>> {
	match params.get("drag") {
		None | Some(Value::Null) => Ok(None),
		Some(d) => session::Drag::from_value(d).map(Some).map_err(|m| invalid(&m, "$.params.drag")),
	}
}

/// One action or drag on `root`: (label, outcome).
fn run_one(root: &Value, params: &Value) -> KernelResult<(String, session::Outcome)> {
	let opts = options(params)?;
	// the object range pins' rebuild (md-pick): edits nothing, answers the live IK state it left
	if params.get("rebuildPins").and_then(Value::as_bool) == Some(true) {
		return Ok(("pose.rebuildPins".to_string(), cc_pose::bind::md_pick::rebuild_pins(root, &opts)));
	}
	// Pose mode's Fill hand-over (PoseKeyBar fill): the keyed frames as the authored spec; edits nothing
	if params.get("fillSpec").and_then(Value::as_bool) == Some(true) {
		return Ok(("pose.fillSpec".to_string(), session::fill_spec(root, &opts, params.get("frameCount").and_then(Value::as_finite))));
	}
	if let Some(drag) = drag_of(params)? {
		return Ok(("pose.drag".to_string(), session::run_drag(root, &drag, &opts)));
	}
	let (action, args) = action_of(params)?;
	let out = session::run(root, &action, &args, &opts);
	Ok((action, out))
}

fn action_of(params: &Value) -> KernelResult<(String, Value)> {
	let action = params.get("action").and_then(Value::as_str).ok_or_else(|| invalid("\"action\" is a motion action id", "$.params.action"))?;
	let args = params.get("args").cloned().unwrap_or_else(|| Value::Obj(Vec::new()));
	if !matches!(args, Value::Obj(_)) {
		return Err(invalid("\"args\" is an object", "$.params.args"));
	}
	Ok((action.to_string(), args))
}

fn answer(store: &Store, receipt: Value, changed: &[String]) -> Value {
	Value::obj(vec![("receipt", receipt), ("revision", Value::num(store.revision() as f64)), ("changed", Value::Arr(changed.iter().map(|c| Value::str(c.clone())).collect()))])
}

fn commit(store: &mut Store, label: &str, root: Value) -> KernelResult<()> {
	let doc = Document::from_value(root)?;
	store.transact(label, |d| {
		*d = doc;
		Ok(())
	})
}

pub fn call(store: &mut Store, params: &Value) -> KernelResult<Value> {
	let key = store as *const Store as usize;
	match params.get("gesture").and_then(Value::as_str) {
		None => {
			if params.get("gesture").is_some_and(|g| !g.is_null()) {
				return Err(invalid("\"gesture\" is begin, update, commit or cancel", "$.params.gesture"));
			}
			let (label, out) = run_one(&store.doc().root, params)?;
			if let Some(root) = out.root {
				commit(store, &label, root)?;
			}
			Ok(answer(store, out.receipt, &out.changed))
		}
		Some("begin") => {
			let g = Gesture { revision: store.revision(), base: store.doc().root.clone(), pending: None };
			GESTURES.with(|m| m.borrow_mut().insert(key, g));
			Ok(Value::obj(vec![("revision", Value::num(store.revision() as f64)), ("gesture", Value::str("open"))]))
		}
		Some("update") => {
			let base = GESTURES.with(|m| m.borrow().get(&key).map(|g| g.base.clone())).ok_or_else(|| KernelError::new(ErrorCode::NotFound, "no gesture is open: begin one first"))?;
			let (label, out) = run_one(&base, params)?;
			GESTURES.with(|m| {
				if let Some(g) = m.borrow_mut().get_mut(&key) {
					g.pending = out.root.clone().map(|r| (label.clone(), r));
				}
			});
			Ok(answer(store, out.receipt, &out.changed))
		}
		Some("commit") => {
			let g = GESTURES.with(|m| m.borrow_mut().remove(&key)).ok_or_else(|| KernelError::new(ErrorCode::NotFound, "no gesture is open"))?;
			if g.revision != store.revision() {
				return Err(KernelError::new(ErrorCode::Conflict, format!("the document is at revision {}, the gesture began on {}", store.revision(), g.revision)));
			}
			let committed = g.pending.is_some();
			if let Some((label, root)) = g.pending {
				commit(store, &label, root)?;
			}
			Ok(Value::obj(vec![("revision", Value::num(store.revision() as f64)), ("committed", Value::Bool(committed))]))
		}
		Some("cancel") => {
			let had = GESTURES.with(|m| m.borrow_mut().remove(&key)).is_some();
			Ok(Value::obj(vec![("revision", Value::num(store.revision() as f64)), ("cancelled", Value::Bool(had))]))
		}
		Some(_) => Err(invalid("\"gesture\" is begin, update, commit or cancel", "$.params.gesture")),
	}
}
