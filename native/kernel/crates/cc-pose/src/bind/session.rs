//! The kernel's `pose` method: one motion bus action (domains/motion.js useMotion, commands/motion.js,
//! commands/motion-timing.js) run on a project document, as the Studio's action path runs it
//! (`window.__cozyclay.runStudioAction`). The motion domain is built over the active scene's cast
//! (`scene.stage.characters`, their saved takes and IK edits), the action runs as one transaction of the motion
//! slice, and the cast rows it changed are written back the way the project file saves them
//! (document-mirrors.js: `ikEdits: ikEditsOf(row)`, `motionTake: savedTakeSource(row.take)`), with the shot
//! document following the take (cast.js syncTimeline). The caller (cc-kernel) commits the new document as one
//! transaction, so undo and redo step it like every kernel edit.
//!
//! The rigs are the rig host's (`super::rigs`): built from the document for each action, placed on the stage at the
//! playhead and posed as the page poses them. A lane call the rig host does not run yet (a drag's solve and clamp)
//! waits, and the action is refused with `NOT_BOUND` (PORT-pose.md, pose-bind), never answered as if it had run.
use crate::m::domains_motion::{js, Motion, MotionHost, PResult, ProtocolError};
use crate::trace::TVal;
use cc_doc::json::Value;
use std::cell::RefCell;
use std::sync::Arc;

/// studio-actions.js studioActionDeclaration for character.setIkKey, removeIkKey and clearIkKeys (the JS's
/// declarations as JSON: text a model reads).
const STUDIO_IK_ACTIONS: &str = include_str!("studio-ik-actions.json");

/// The shot document while an action runs: what cast.js syncTimeline reads and writes.
#[derive(Clone, Debug)]
struct Timeline {
	frame_count: f64,
	shots: TVal,
	/// Each character's published take length (cast.publishMotion: the entry's sessionMotion.frames).
	frames: Vec<(String, f64)>,
	changed: bool,
}

thread_local! {
	static TIMELINE: RefCell<Option<Timeline>> = const { RefCell::new(None) };
}

/// cast.js syncTimeline(follow): grow the timeline to the content (never shorter than 24 or than it is), with the
/// shots `follow` moves; timelineSpan never ends under a shot.
fn sync_timeline(follow: Option<(f64, f64)>) {
	TIMELINE.with(|t| {
		let mut t = t.borrow_mut();
		let Some(t) = t.as_mut() else { return };
		let shots = match follow {
			Some((old_end, new_end)) => crate::m::commands_motion_timing::shots_following_take(&t.shots, old_end, new_end),
			None => t.shots.clone(),
		};
		// timelineContentExtent(characters, active, buffer motion): the longest installed take
		let extent = t.frames.iter().fold(0f64, |m, (_, f)| m.max(*f));
		// timelineSpan(extent, shots, currentCount)
		let shot_end = js::arr(&shots).iter().fold(0f64, |m, s| match s.get("endFrame") {
			TVal::Num(e) if e.is_finite() => m.max(e + 1.0),
			_ => m,
		});
		let span = (if extent > 0.0 { extent } else { t.frame_count }).max(shot_end);
		let next = 24f64.max(t.frame_count).max(span);
		// cast.js setTimeline: writes when a follow is given or the count changes
		if follow.is_some() || next != t.frame_count {
			if follow.is_some() && shots != t.shots {
				t.shots = shots;
				t.changed = true;
			}
			if next != t.frame_count {
				t.frame_count = next;
				t.changed = true;
			}
		}
	});
}

/// The timing actions' follow (commands/motion-timing.js: `syncTimeline(shots => shotsFollowingTake(...))`).
pub(crate) fn sync_timeline_following(m: &mut Motion, old_end: f64, new_end: f64) {
	// the take lengths as the domain renders them now (the edit just written)
	let ids: Vec<String> = js::arr(&m.domain.read()).iter().map(|r| r.get("id").str().to_string()).collect();
	let mut frames = Vec::new();
	for id in ids {
		if let Some(take) = m.domain.motion_for(&id) {
			frames.push((id, take.get("frames").num()));
		}
	}
	TIMELINE.with(|t| {
		if let Some(t) = t.borrow_mut().as_mut() {
			for (id, f) in frames {
				match t.frames.iter_mut().find(|(k, _)| *k == id) {
					Some(e) => e.1 = f,
					None => t.frames.push((id, f)),
				}
			}
		}
	});
	sync_timeline(Some((old_end, new_end)));
}

/// What the Studio page gives the motion domain, read from the project document.
struct DocHost {
	rows: TVal,
	scene_objects: TVal,
	active: Option<String>,
	frame: f64,
	fps: f64,
	states: Vec<(String, TVal)>,
	detached: TVal,
	live: Option<String>,
	loaded: Option<String>,
	decls: Vec<Value>,
}

/// character-name.js CHARACTER_MODEL_LABELS of an English page in the cube look.
fn model_label(model: &str) -> Option<String> {
	match model {
		"y-bot-tpose" => Some("Y Bot (old)".to_string()),
		"x-bot-tpose" => Some("Cube figure".to_string()),
		"proxy-figure" => Some("Capsule figure".to_string()),
		_ => None,
	}
}

impl MotionHost for DocHost {
	fn model_label(&self, model: &str) -> Option<String> {
		model_label(model)
	}
	/// character-kind.js refuseRigOnly where no model is imported: a capsule figure's refusal (English).
	fn refuse_rig_only(&self, character: &TVal, feature: &str) -> PResult<()> {
		if !matches!(character.get("model"), TVal::Str(m) if m == "proxy-figure") {
			return Ok(());
		}
		let label = match feature {
			"rig" => "the rig",
			"ik" => "IK",
			"pose" => "Pose mode",
			"motion" => "Compiled motion",
			"take" => "Loading a take",
			other => other,
		};
		Err(ProtocolError::new("TARGET_NOT_READY", format!("Capsule figures have no rig - {label} works on rigged characters only.")))
	}
	fn current_frame(&self) -> f64 {
		self.frame
	}
	fn tl_frame_count(&self) -> Option<f64> {
		Some(TIMELINE.with(|t| t.borrow().as_ref().map(|t| t.frame_count).unwrap_or(1.0)))
	}
	fn tl_fps(&self) -> f64 {
		self.fps
	}
	fn rig(&self, id: &str) -> Option<TVal> {
		let row = js::arr(&self.rows).iter().find(|r| r.get("id").str() == id).cloned()?;
		super::rigs::rig(id, &row, self.frame)
	}
	fn rig_ids(&self) -> Vec<String> {
		js::arr(&self.rows).iter().map(|r| r.get("id").str().to_string()).filter(|id| self.rig(id).is_some()).collect()
	}
	/// app-stage.jsx REST_BONES (stage-startup-defaults.js): every POSE_BONES id at [0, 0, 0].
	fn rest_bones(&self) -> TVal {
		TVal::Obj(crate::m::poses::POSE_BONES.iter().map(|(id, _)| (id.to_string(), TVal::Arr(vec![TVal::Num(0.0); 3]))).collect())
	}
	/// App.jsx poseMemberAtFrame(rig, clip, ikState, frame, blendFrames).
	fn pose_member_at_frame(&mut self, rig_id: &str, motion: Option<&TVal>, state: Option<&TVal>, frame: f64, blend: Option<f64>) {
		super::rigs::pose_member_at_frame(rig_id, motion, state, frame, blend);
	}
	/// character-playback.js playTakeFrame(rig, take, frame).
	fn play_take_frame(&mut self, rig_id: &str, take: &TVal, frame: f64) {
		super::rigs::play_take_frame(rig_id, take, frame);
	}
	fn cast_rows(&self) -> TVal {
		self.rows.clone()
	}
	fn scene_objects(&self) -> TVal {
		self.scene_objects.clone()
	}
	fn publish_motion(&mut self, id: &str, take: Option<&Arc<TVal>>) {
		let frames = take.map(|t| t.get("frames").num()).filter(|f| f.is_finite());
		TIMELINE.with(|t| {
			if let Some(t) = t.borrow_mut().as_mut() {
				t.frames.retain(|(k, _)| k != id);
				if let Some(f) = frames {
					t.frames.push((id.to_string(), f));
				}
			}
		});
	}
	fn sync_timeline(&mut self) {
		sync_timeline(None);
	}
	fn ik_states(&mut self) -> &mut Vec<(String, TVal)> {
		&mut self.states
	}
	fn live_ik_id(&self) -> Option<String> {
		self.live.clone()
	}
	fn set_live_ik_id(&mut self, id: String) {
		self.live = Some(id);
	}
	fn detached_live_ik(&mut self) -> &mut TVal {
		&mut self.detached
	}
	fn loaded_layer(&self) -> Option<String> {
		self.loaded.clone()
	}
	fn set_loaded_layer(&mut self, id: Option<String>) {
		self.loaded = id;
	}
	fn active_char_id(&self) -> Option<String> {
		self.active.clone()
	}
	fn read_studio_state(&self) -> TVal {
		let frames = self.tl_frame_count().unwrap_or(1.0);
		js::obj(vec![("frameCount", js::n(frames)), ("characters", self.rows.clone()), ("activeCharacterId", self.active.as_deref().map(js::s).unwrap_or(TVal::Null))])
	}
	fn studio_action_declaration(&self, id: &str) -> Value {
		self.decls.iter().find(|d| d.get("id").and_then(Value::as_str) == Some(id)).cloned().unwrap_or(Value::Null)
	}
}

/// What `run` answers: the bus receipt `{ ok, code, message, output }` and the document after the action (None when
/// the action changed nothing).
pub struct Outcome {
	pub receipt: Value,
	pub root: Option<Value>,
	/// The ids of the cast rows the action changed.
	pub changed: Vec<String>,
}

/// Options of a run: which character is active (the Studio's selection; default the first of the cast) and the
/// timeline frame the playhead is on.
#[derive(Clone, Debug, Default)]
pub struct RunOptions {
	pub active: Option<String>,
	pub frame: f64,
}

fn scene_path(root: &Value) -> Option<usize> {
	let list = root.get("scenes")?.get("scenes")?.as_arr()?;
	if list.is_empty() {
		return None;
	}
	let active = root.get("scenes").and_then(|s| s.get("activeSceneId")).and_then(Value::as_str);
	Some(list.iter().position(|s| active.is_some() && s.get("id").and_then(Value::as_str) == active).unwrap_or(0))
}

fn scene(root: &Value) -> Option<&Value> {
	root.get("scenes")?.get("scenes")?.as_arr()?.get(scene_path(root)?)
}

fn scene_mut(root: &mut Value) -> Option<&mut Value> {
	let at = scene_path(root)?;
	root.get_mut("scenes")?.get_mut("scenes")?.as_arr_mut()?.get_mut(at)
}

fn decls() -> Vec<Value> {
	cc_doc::json::parse(STUDIO_IK_ACTIONS).ok().and_then(|v| v.as_arr().map(|a| a.to_vec())).unwrap_or_default()
}

/// The motion domain and its commands over the cast of `root`'s active scene (useMotion as App.jsx mounts it).
fn motion_of(root: &Value, opts: &RunOptions) -> Result<Motion, ProtocolError> {
	super::rigs::clear();
	let scene = scene(root).ok_or_else(|| ProtocolError::new("TARGET_NOT_READY", "The project has no scene."))?;
	let characters = scene.get("stage").and_then(|s| s.get("characters")).cloned().unwrap_or(Value::Arr(Vec::new()));
	let rows = js::from_json(&characters);
	let active = opts.active.clone().or_else(|| js::arr(&rows).first().map(|r| r.get("id").str().to_string()));
	let shot_doc = scene.get("shotDocument");
	let frame_count = shot_doc.and_then(|s| s.get("frameCount")).and_then(Value::as_finite).unwrap_or(360.0);
	let shots = shot_doc.and_then(|s| s.get("shots")).map(js::from_json).unwrap_or(TVal::Arr(Vec::new()));
	let fps = shot_doc.and_then(|s| s.get("fps")).and_then(Value::as_finite).unwrap_or(24.0);
	TIMELINE.with(|t| *t.borrow_mut() = Some(Timeline { frame_count, shots, frames: Vec::new(), changed: false }));
	let host = DocHost {
		rows,
		scene_objects: scene.get("objects").map(js::from_json).unwrap_or(TVal::Arr(Vec::new())),
		active,
		frame: opts.frame,
		fps,
		states: Vec::new(),
		detached: TVal::Obj(Vec::new()),
		live: None,
		loaded: None,
		decls: decls(),
	};
	let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Motion::new(Box::new(host), Box::new(super::lanes::BoundLanes))));
	built.map_err(|p| ProtocolError::new("NOT_BOUND", panic_text(&p)))
}

fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
	p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "the port stopped".to_string())
}

fn refused(code: &str, message: &str) -> Value {
	Value::obj(vec![("ok", Value::Bool(false)), ("code", Value::str(code)), ("message", Value::str(message)), ("output", Value::Null)])
}

/// studio-error-codes.js STUDIO_ERROR_CODES: the codes a receipt or failure may carry.
const STUDIO_ERROR_CODES: [&str; 35] = [
	"INVALID_ARGUMENT", "INVALID_CONTEXT", "INVALID_IDENTITY", "INVALID_TURN_ID", "INVALID_SESSION_ID", "INVALID_RECEIPT", "INVALID_RANGE", "INVALID_REQUEST",
	"UNKNOWN_TOOL", "DUPLICATE_NAME", "CONTEXT_LIMIT", "CONTEXT_TOO_LARGE", "AMBIGUOUS_TARGET", "AMBIGUOUS_BASIS", "TARGET_NOT_READY", "TARGET_BUSY",
	"STALE_TARGET", "STALE_SCENE", "STALE_ENVIRONMENT", "STALE_CURSOR", "CAPABILITY_MISSING", "LIVE_HUB_UNAVAILABLE", "AUTH_REQUIRED", "RATE_LIMITED", "BACKEND_UNAVAILABLE",
	"VERIFICATION_FAILED", "CANCELLED", "UNCERTAIN_APPLY", "UNDO_CONFLICT", "CONFIRMATION_REQUIRED", "TIMEOUT", "UNDO_EXPIRED", "INTERNAL_ERROR", "SCOPE_DENIED", "SCOPE_BUSY",
];

/// command-bus.js refusal: validateReceipt's failure schema allows only STUDIO_ERROR_CODES, so a refusal with any
/// other code (a range pin's OUT_OF_RANGE) is itself refused, and the caller gets that error
/// (studio-schema-errors.js enumRefusal at `$.code`: the value previewed, the list cut after 24).
fn receipt_code_refusal(code: &str) -> Option<Value> {
	if STUDIO_ERROR_CODES.contains(&code) {
		return None;
	}
	let text = Value::str(code).to_json();
	let preview = if text.chars().count() > 40 { format!("{}...", text.chars().take(37).collect::<String>()) } else { text };
	let list = format!("{}, ... ({} in all)", STUDIO_ERROR_CODES[..24].join(", "), STUDIO_ERROR_CODES.len());
	Some(Value::obj(vec![("ok", Value::Bool(false)), ("code", Value::str("INVALID_RECEIPT")), ("message", Value::str(&format!("$.code: {preview} is not one of: {list}.")))]))
}

/// document-mirrors.js ikEditsOf(row).
fn ik_edits_of(row: &TVal) -> TVal {
	let keys = row.get("ikKeys");
	let pins = row.get("ikPins");
	if js::arr(keys).is_empty() && js::arr(pins).is_empty() {
		return TVal::Null;
	}
	js::obj(vec![("keys", keys.clone()), ("pins", js::or(pins, TVal::Arr(vec![]))), ("pinResiduals", js::or(row.get("ikPinResiduals"), TVal::Arr(vec![])))])
}

/// Runs one motion bus action `action` with `args` on the project document `root`.
pub fn run(root: &Value, action: &str, args: &Value, opts: &RunOptions) -> Outcome {
	let mut m = match motion_of(root, opts) {
		Ok(m) => m,
		Err(e) => return Outcome { receipt: refused(&e.code, &e.message), root: None, changed: Vec::new() },
	};
	let before = m.domain.read();
	// the action's arguments as the bus hands them to the handler (the id is the action, not an argument)
	let args = match js::from_json(args) {
		TVal::Obj(f) => TVal::Obj(f.into_iter().filter(|(k, _)| k != "id").collect()),
		_ => TVal::Obj(Vec::new()),
	};
	let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.bus_run(action, &args)));
	let receipt = match ran {
		Ok(r) => r,
		Err(p) => {
			TIMELINE.with(|t| *t.borrow_mut() = None);
			return Outcome { receipt: refused("NOT_BOUND", &panic_text(&p)), root: None, changed: Vec::new() };
		}
	};
	let after = m.domain.read();
	let timeline = TIMELINE.with(|t| t.borrow_mut().take()).unwrap_or(Timeline { frame_count: 0.0, shots: TVal::Null, frames: Vec::new(), changed: false });
	let receipt_value = match receipt.code.as_deref().filter(|_| !receipt.ok).and_then(receipt_code_refusal) {
		Some(refusal) => refusal,
		None => js::to_json(&receipt.to_tval()),
	};
	if !receipt.ok || (Arc::ptr_eq(&before, &after) && !timeline.changed) {
		return Outcome { receipt: receipt_value, root: None, changed: Vec::new() };
	}
	let mut next = root.clone();
	let mut changed = Vec::new();
	if let Some(scene) = scene_mut(&mut next) {
		if let Some(chars) = scene.get_mut("stage").and_then(|s| s.get_mut("characters")).and_then(Value::as_arr_mut) {
			for c in chars.iter_mut() {
				let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
				let (Some(was), Some(row)) = (js::arr(&before).iter().find(|r| r.get("id").str() == id), js::arr(&after).iter().find(|r| r.get("id").str() == id)) else { continue };
				if was == row {
					continue;
				}
				changed.push(id);
				c.set("ikEdits", js::to_json(&ik_edits_of(row)));
				let saved = crate::m::domains_motion_take_source::saved_take_source(row.get("take"));
				c.set("motionTake", js::to_json(&saved));
			}
		}
		if timeline.changed {
			if let Some(shot_doc) = scene.get_mut("shotDocument") {
				shot_doc.set("frameCount", Value::Num(timeline.frame_count));
				shot_doc.set("shots", js::to_json(&timeline.shots));
			}
		}
	}
	Outcome { receipt: receipt_value, root: Some(next), changed }
}
