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
use crate::m::domains_motion::{js, DragTarget, Motion, MotionHost, PResult, ProtocolError};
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
	/// `shared.ikBodyDragRef.current`: a body drag captured its plant points.
	body_drag: bool,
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
	/// locale.js ko() on an English page; the other two are kept for a text that is then told (pose-rest).
	fn ko(&self, en: &str, ko: &str, zh: Option<&str>) -> String {
		super::rest::pick(en, ko, zh)
	}
	/// `appContext.notify(text)`: what the page shows as a toast, told back in the receipt (pose-rest).
	fn notify(&mut self, text: &str) {
		super::rest::notify(text);
	}
	/// `shared.attachFrameRef.current(characterId, bone)`: the frame a carried object rides, on the live rig.
	fn attach_frame(&self, character_id: &str, bone: Option<&str>) -> Option<crate::types::M4> {
		super::rigs::attach_frame(character_id, bone)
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
	fn ik_body_drag(&self) -> bool {
		self.body_drag
	}
	fn set_ik_body_drag(&mut self, on: bool) {
		self.body_drag = on;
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
pub(super) fn motion_of(root: &Value, opts: &RunOptions) -> Result<Motion, ProtocolError> {
	super::rigs::clear();
	super::rest::clear();
	let scene = scene(root).ok_or_else(|| ProtocolError::new("TARGET_NOT_READY", "The project has no scene."))?;
	super::rigs::set_figure_body(scene.get("stage").and_then(|s| s.get("figureBody")).and_then(Value::as_f64));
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
		body_drag: false,
	};
	super::drag::set_cast(&host.rows);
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
	let (next, changed) = write_back(root, &before, &after, &timeline);
	Outcome { receipt: receipt_value, root: Some(next), changed }
}

/// The document `root` with the cast rows the action changed (`before` -> `after` of the motion slice) written as
/// the project file saves them, and the shot document following the timeline.
fn write_back(root: &Value, before: &TVal, after: &TVal, timeline: &Timeline) -> (Value, Vec<String>) {
	let mut next = root.clone();
	let mut changed = Vec::new();
	if let Some(scene) = scene_mut(&mut next) {
		if let Some(chars) = scene.get_mut("stage").and_then(|s| s.get_mut("characters")).and_then(Value::as_arr_mut) {
			for c in chars.iter_mut() {
				let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
				let (Some(was), Some(row)) = (js::arr(before).iter().find(|r| r.get("id").str() == id), js::arr(after).iter().find(|r| r.get("id").str() == id)) else { continue };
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
	(next, changed)
}

// ------------------------------------------------------------------------------------------------------------------
// A Pose mode drag (page-pose): the handles' onSolve calls through the motion domain, then the drag's end
// ------------------------------------------------------------------------------------------------------------------

/// What a handle drag hands the solver (posestudio.jsx onSolve's payload).
#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
	/// A chain or mid handle's target point.
	Point([f64; 3]),
	/// A ring or trackball swing.
	Swing { axis: [f64; 3], angle: f64, start_quat: [f64; 4], start_parent_quat: [f64; 4] },
	/// The hips' arrow translate.
	Translate { world_delta: [f64; 3], start_local_pos: [f64; 3] },
	/// The finger panel's bend of a whole finger (`{ curl }`).
	Curl(f64),
	/// Auto Pose's answer: the bones it writes (`bones: [{ name, quaternion, position }]`).
	Bones(Vec<crate::m::poser_ui_rig_bridge::WrittenBone>),
}

/// One onSolve(kind, trackId, payload, { bypass }) call.
#[derive(Clone, Debug, PartialEq)]
pub struct Solve {
	pub kind: String,
	pub track: String,
	pub payload: Payload,
	pub bypass: bool,
}

/// A drag as the page makes it: its solves in order; `end`: the pointer went up (ikDragEnd); `apply`: then Apply
/// range (applyPendingIkEdit, Fix mode off); `fix_mode`: fix-door.js fixModeOn().
#[derive(Clone, Debug)]
pub struct Drag {
	pub solves: Vec<Solve>,
	pub end: bool,
	pub apply: bool,
	pub fix_mode: bool,
	/// The key bar's presses after the drag, in order.
	pub after: Vec<After>,
	/// Where the page holds the chain handles (`Editor::open_with`); empty: seeded on the effectors.
	pub targets: Vec<(String, [f64; 3])>,
}

/// A key bar press (shell/PoseKeyBar.jsx): K (key) keys the whole body as it stands at the playhead with where the
/// character stands; Breakdown keys the pose between the nearest keys on each side by a weight.
#[derive(Clone, Debug, PartialEq)]
pub enum After {
	Key,
	Breakdown(f64),
	/// A panel's press (pose-rest): the range pin panel, the timeline's key move.
	Control(super::rest::Control),
}

fn nums<const N: usize>(v: Option<&Value>) -> Option<[f64; N]> {
	let a = v?.as_arr()?;
	if a.len() != N {
		return None;
	}
	let mut out = [0.0; N];
	for (o, x) in out.iter_mut().zip(a) {
		*o = x.as_f64()?;
	}
	Some(out)
}

impl Solve {
	/// `{ kind, track, target: [x, y, z] }`, `{ kind, track, axis, angle, startQuat, startParentQuat }` or
	/// `{ kind, track, worldDelta, startLocalPos }`, with `bypass` (Alt held).
	pub fn from_value(v: &Value) -> Option<Solve> {
		let kind = v.get("kind")?.as_str()?.to_string();
		// Auto Pose's write names no track (`ikSolve("poser", null, write)`)
		let track = match v.get("track") {
			None | Some(Value::Null) if kind == "poser" => String::new(),
			t => t?.as_str()?.to_string(),
		};
		let payload = if kind == "poser" {
			Payload::Bones(super::rest::bones_of(v.get("bones")?)?)
		} else if let (true, Some(c)) = (kind == "finger", v.get("curl").and_then(Value::as_f64)) {
			Payload::Curl(c)
		} else if let Some(t) = nums::<3>(v.get("target")) {
			Payload::Point(t)
		} else if let Some(axis) = nums::<3>(v.get("axis")) {
			Payload::Swing { axis, angle: v.get("angle")?.as_f64()?, start_quat: nums::<4>(v.get("startQuat"))?, start_parent_quat: nums::<4>(v.get("startParentQuat"))? }
		} else {
			Payload::Translate { world_delta: nums::<3>(v.get("worldDelta"))?, start_local_pos: nums::<3>(v.get("startLocalPos"))? }
		};
		Some(Solve { kind, track, payload, bypass: v.get("bypass").and_then(Value::as_bool).unwrap_or(false) })
	}
	pub fn to_value(&self) -> Value {
		let arr = |a: &[f64]| Value::Arr(a.iter().map(|x| Value::Num(*x)).collect());
		let mut f = vec![("kind", Value::str(&self.kind)), ("track", Value::str(&self.track))];
		match &self.payload {
			Payload::Point(t) => f.push(("target", arr(t))),
			Payload::Swing { axis, angle, start_quat, start_parent_quat } => {
				f.extend([("axis", arr(axis)), ("angle", Value::Num(*angle)), ("startQuat", arr(start_quat)), ("startParentQuat", arr(start_parent_quat))]);
			}
			Payload::Translate { world_delta, start_local_pos } => f.extend([("worldDelta", arr(world_delta)), ("startLocalPos", arr(start_local_pos))]),
			Payload::Curl(c) => f.push(("curl", Value::Num(*c))),
			Payload::Bones(list) => f.push(("bones", super::rest::bones_value(list))),
		}
		if self.bypass {
			f.push(("bypass", Value::Bool(true)));
		}
		Value::obj(f)
	}
}

impl Drag {
	/// Whether the drag opens Pose mode first: not for presses alone that need none (a timeline key move, pose-rest).
	pub fn opens_pose_mode(&self) -> bool {
		!(self.solves.is_empty() && !self.after.is_empty() && self.after.iter().all(|a| matches!(a, After::Control(c) if !c.needs_pose_mode())))
	}
	/// `{ solves: [...], end?, apply?, fixMode? }` (fixMode defaults to on, as the Studio starts).
	pub fn from_value(v: &Value) -> Result<Drag, String> {
		let list = v.get("solves").and_then(Value::as_arr).ok_or("\"solves\" is a list of handle solves")?;
		let solves = list.iter().enumerate().map(|(i, s)| Solve::from_value(s).ok_or(format!("solves[{i}] is not a handle solve"))).collect::<Result<Vec<_>, _>>()?;
		let flag = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
		let mut after = Vec::new();
		for (i, a) in v.get("after").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default().iter().enumerate() {
			match (a.as_str(), a.get("breakdown").and_then(Value::as_f64)) {
				(Some("key"), _) => after.push(After::Key),
				(_, Some(w)) => after.push(After::Breakdown(w)),
				_ => match super::rest::Control::from_value(a) {
					Some(c) => after.push(After::Control(c)),
					None => return Err(format!("after[{i}] is \"key\", {{ breakdown: weight }}, {{ rangePin: draft }}, {{ rangePinPreview: draft }}, {{ removePin: id }}, {{ moveKey: [from, to] }}, {{ addKey: true }}, {{ deleteKey: frame }}, {{ fixKey: {{ op, part, ... }} }}, {{ mergeFix: {{ part }} }} or {{ fillSpec: {{ frameCount }} }}")),
				},
			}
		}
		let end = flag("end", !solves.is_empty());
		let mut targets = Vec::new();
		if let Some(Value::Obj(t)) = v.get("targets") {
			for (k, p) in t {
				targets.push((k.clone(), nums::<3>(Some(p)).ok_or(format!("targets.{k} is a point"))?));
			}
		}
		Ok(Drag { solves, end, apply: flag("apply", false), fix_mode: flag("fixMode", true), after, targets })
	}
}

/// Pose mode on the active character as the page shows it at the playhead (App.jsx: the IK rig resolved, the take's
/// frame, the layer evaluated; toggleIkMode seeds the handles on that pose).
fn open_pose_mode(m: &mut Motion) -> Result<(), ProtocolError> {
	let live = m.domain.live_ik();
	m.ctl.ik_chains = live.get("chains").clone();
	m.ctl.ik_fk_joints = live.get("fkJoints").clone();
	let active = m.domain.host.active_char_id().unwrap_or_default();
	let frame = m.domain.host.tl_frame();
	let motion = m.motion();
	let evaluate = |m: &mut Motion, ik_mode: bool| {
		m.domain.host.pose_member_at_frame(&active, motion.as_deref(), None, frame, None);
		let state = m.domain.live_ik();
		if m.ctl.ik_chains.truthy() && (ik_mode || !js::map_entries(state.get("keys")).is_empty()) {
			let blend = if motion.is_some() { crate::m::domains_motion::IK_CORRECTION_BLEND_FRAMES } else { 0.0 };
			m.domain.lanes.ik_evaluate(&m.ctl.ik_chains, &state, frame, &m.ctl.ik_fk_joints, blend);
		}
	};
	evaluate(m, false);
	if !m.ctl.ik_chains.truthy() {
		return Err(ProtocolError::new("TARGET_NOT_READY", "Load a character to pose it — Pose mode edits its rig with IK"));
	}
	m.toggle_ik_mode()?;
	evaluate(m, true);
	Ok(())
}

/// Pose mode on a project document, held open across a drag: the motion domain, its controller and the live rigs
/// (the rig host is per thread, so one editor at a time on a thread). `open` enters Pose mode on the active character
/// at the playhead; each `solve` is one handle event (domains/motion.js ikSolve); `finish` ends the drag and answers
/// the document as the project file saves it.
/// The active character's live rig in Pose mode (`Editor::active_rig`).
pub struct ActiveRig {
	pub rig: crate::types::Rig,
	pub ik: crate::types::IkRig,
	pub fingers: Vec<String>,
	pub targets: Vec<(String, [f64; 3])>,
}

pub struct Editor {
	m: Motion,
	root: Value,
	before: Arc<TVal>,
}

fn caught<T>(f: impl FnOnce() -> Result<T, ProtocolError>) -> Result<T, Value> {
	match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
		Ok(Ok(v)) => Ok(v),
		Ok(Err(e)) => {
			TIMELINE.with(|t| *t.borrow_mut() = None);
			Err(refused(&e.code, &e.message))
		}
		Err(p) => {
			TIMELINE.with(|t| *t.borrow_mut() = None);
			Err(refused("NOT_BOUND", &panic_text(&p)))
		}
	}
}

fn target_of(kind: &str, p: &Payload) -> DragTarget<'static> {
	match p {
		// a finger's gesture is its own target form (fingers.js: `{ curl }` or the fingertip's point)
		Payload::Curl(c) => DragTarget::Finger(js::obj(vec![("curl", js::n(*c))])),
		Payload::Point(p) if kind == "finger" => DragTarget::Finger(TVal::V3(*p)),
		// Auto Pose's write is run by Editor::solve, never through here
		Payload::Bones(_) => DragTarget::Finger(TVal::Undef),
		Payload::Point(p) => DragTarget::Point(*p),
		Payload::Swing { axis, angle, start_quat, start_parent_quat } => DragTarget::Swing { axis: *axis, angle: *angle, start_quat: *start_quat, start_parent_quat: *start_parent_quat },
		Payload::Translate { world_delta, start_local_pos } => DragTarget::Translate { world_delta: *world_delta, start_local_pos: *start_local_pos },
	}
}

impl Editor {
	/// Pose mode on `root` at `opts` (active character, playhead) with Fix mode `fix_mode`; a refusal answers its
	/// receipt.
	pub fn open(root: &Value, opts: &RunOptions, fix_mode: bool) -> Result<Editor, Value> {
		Editor::open_with(root, opts, fix_mode, &[])
	}

	/// The same, the chain handles where the page holds them (`targets`: the live IK state's targets of the Pose mode
	/// the page has open; a target is seeded on the effector only when Pose mode opens or the playhead moves, so after
	/// a drag a chain's handle stays where the drag clamped it).
	pub fn open_with(root: &Value, opts: &RunOptions, fix_mode: bool, targets: &[(String, [f64; 3])]) -> Result<Editor, Value> {
		Editor::open_as(root, opts, fix_mode, targets, true)
	}

	/// The same, Pose mode opened only when `pose` (a timeline key move needs no Pose mode).
	pub fn open_as(root: &Value, opts: &RunOptions, fix_mode: bool, targets: &[(String, [f64; 3])], pose: bool) -> Result<Editor, Value> {
		super::drag::set_fix_mode(fix_mode);
		let mut m = motion_of(root, opts).map_err(|e| refused(&e.code, &e.message))?;
		let before = m.domain.read();
		if pose {
			caught(|| open_pose_mode(&mut m))?;
		}
		// Pose mode's own toast is the opening's, not the edit's
		super::rest::clear();
		if !targets.is_empty() {
			let mut live = m.domain.live_ik();
			if let TVal::Obj(f) = &mut live {
				if let Some((_, map)) = f.iter_mut().find(|(k, _)| k == "targets") {
					for (t, p) in targets {
						if js::map_has(map, &js::s(t)) {
							js::map_set(map, js::s(t), TVal::V3(*p));
						}
					}
				}
			}
			m.domain.set_live_ik(live);
		}
		Ok(Editor { m, root: root.clone(), before })
	}

	/// One handle event: onSolve(kind, trackId, payload, { bypass }).
	pub fn solve(&mut self, s: &Solve) -> Result<(), Value> {
		let m = &mut self.m;
		caught(|| {
			if let Payload::Bones(list) = &s.payload {
				// poser-controller.js write(bones): the bones on the active rig, then every track Auto Pose keys
				let id = m.domain.host.active_char_id().unwrap_or_default();
				let mut write = |touch: &mut dyn FnMut(&str)| {
					super::rest::write_bones(&id, list);
					for t in crate::m::poser_ui_rig_bridge::POSER_KEY_TRACKS {
						touch(t);
					}
				};
				m.ik_solve("poser", &s.track, DragTarget::Poser(&mut write), None, s.bypass);
				return Ok(());
			}
			m.ik_solve(&s.kind, &s.track, target_of(&s.kind, &s.payload), None, s.bypass);
			Ok(())
		})
	}

	/// A panel's press (pose-rest): the range pin panel's Apply, preview and delete, the timeline's key move.
	pub fn control(&mut self, c: &super::rest::Control) -> Result<(), Value> {
		let m = &mut self.m;
		caught(|| c.run(m))
	}

	/// The active character's live rig as it stands now: the rig, what resolveIkRig found on it, the finger tracks
	/// among its FK joints, and the chain targets of the live IK state (where a chain handle sits).
	pub fn active_rig(&mut self) -> Option<ActiveRig> {
		let id = self.m.domain.host.active_char_id()?;
		let (rig, ik, fingers) = super::rigs::live_rig(&id)?;
		let targets = crate::m::motion_ik::ik_state_of(&self.m.domain.live_ik()).targets;
		Some(ActiveRig { rig, ik, fingers, targets })
	}

	/// The drag's end (ikDragEnd: a fix island with Fix mode on, the pending range edit with it off) when `end`, then
	/// Apply range when `apply`.
	pub fn end_drag(&mut self, end: bool, apply: bool) -> Result<(), Value> {
		let m = &mut self.m;
		caught(|| {
			if end {
				m.ik_drag_end()?;
			}
			if apply {
				m.apply_pending_ik_edit()?;
			}
			Ok(())
		})
	}

	fn active(&self) -> String {
		self.m.domain.host.active_char_id().unwrap_or_default()
	}

	/// PoseKeyBar.jsx key(at): `motion.keyAll(id, at, placementOf(entry, layer.ikKeys, at))` at the playhead.
	pub fn key(&mut self) -> Result<(), Value> {
		let (id, at) = (self.active(), self.m.domain.host.tl_frame());
		let m = &mut self.m;
		caught(|| {
			let keys = m.domain.layer(&id).get("ikKeys").clone();
			let rows = m.domain.host.cast_rows();
			let entry = js::arr(&rows).iter().find(|r| r.get("id").str() == id).cloned().unwrap_or(TVal::Undef);
			let placement = crate::m::motion_pose_fill::placement_of(&entry, &keys, at);
			let r = crate::m::domains_motion_pose_keys::key_all(m, &id, at, &placement)?;
			if !r.ok {
				return Err(ProtocolError::new(r.code.as_deref().unwrap_or(""), r.message.clone().unwrap_or_default()));
			}
			Ok(())
		})
	}

	/// PoseKeyBar.jsx breakdown(): the pose between the nearest keys on each side of the playhead (pose-breakdown.js),
	/// keyed with the placement between theirs; nothing without a key on both sides.
	pub fn breakdown(&mut self, weight: f64) -> Result<(), Value> {
		use crate::m::motion_pose_breakdown::{breakdown_neighbors, breakdown_placement, slerp};
		let (id, frame) = (self.active(), self.m.domain.host.tl_frame());
		let m = &mut self.m;
		caught(|| {
			let live = m.domain.live_ik();
			let keyed = m.domain.lanes.ik_keyframes(&live);
			let Some((before, after, _)) = breakdown_neighbors(&keyed, frame) else { return Ok(()) };
			if m.domain.rig_for(&id).is_none() {
				return Err(ProtocolError::new("TARGET_NOT_READY", m.domain.host.ko("The character rig is not loaded.", "인물 리그가 로드되지 않았어요.", Some("角色的骨骼尚未加载。"))));
			}
			let keys = m.domain.layer(&id).get("ikKeys").clone();
			let current = super::rigs::snapshot_local(&id);
			crate::m::domains_motion_pose_keys::pose_rig_at(&mut m.domain, &id, before);
			let a = super::rigs::snapshot_local(&id);
			crate::m::domains_motion_pose_keys::pose_rig_at(&mut m.domain, &id, after);
			let b = super::rigs::snapshot_local(&id);
			crate::m::domains_motion_pose_keys::pose_rig_at(&mut m.domain, &id, frame);
			super::rigs::set_local(&id, &|n| current.iter().find(|(k, ..)| k == n).map(|(_, p, q)| (*p, *q)));
			let t = 0f64.max(1f64.min(weight));
			super::rigs::set_local(&id, &|n| {
				let (_, pa, qa) = a.iter().find(|(k, ..)| k == n)?;
				let (_, pb, qb) = b.iter().find(|(k, ..)| k == n)?;
				Some(([0, 1, 2].map(|k| pa[k] + (pb[k] - pa[k]) * t), slerp(*qa, *qb, t)))
			});
			let rows = m.domain.host.cast_rows();
			let entry = js::arr(&rows).iter().find(|r| r.get("id").str() == id).cloned().unwrap_or(TVal::Undef);
			let xzr = |f: f64| {
				let p = crate::m::motion_pose_fill::placement_of(&entry, &keys, f);
				[p.get("x").num(), p.get("z").num(), p.get("rot").num()]
			};
			let [x, z, rot] = breakdown_placement(xzr(before), xzr(after), weight);
			let placement = js::obj(vec![("x", js::n(x)), ("z", js::n(z)), ("rot", js::n(rot))]);
			let r = crate::m::domains_motion_pose_keys::key_all(m, &id, frame, &placement)?;
			if !r.ok {
				return Err(ProtocolError::new(r.code.as_deref().unwrap_or(""), r.message.clone().unwrap_or_default()));
			}
			Ok(())
		})
	}

	/// The document as the project file saves it after what this editor did; the receipt says whether an edit waits
	/// in preview (Fix mode off) and what the drag told the user.
	pub fn outcome(self) -> Outcome {
		let pending = self.m.ctl.pending_ik_edit.is_some();
		let range = match &self.m.ctl.pending_ik_edit {
			Some(p) => Value::obj(vec![("startFrame", Value::Num(p.start_frame)), ("endFrame", Value::Num(p.end_frame))]),
			None => Value::Null,
		};
		let after = self.m.domain.read();
		let timeline = TIMELINE.with(|t| t.borrow_mut().take()).unwrap_or(Timeline { frame_count: 0.0, shots: TVal::Null, frames: Vec::new(), changed: false });
		let mut told: Vec<Value> = super::drag::told().into_iter().map(|t| Value::Arr(t.into_iter().map(Value::Str).collect())).collect();
		told.extend(super::rest::notified());
		let told = Value::Arr(told);
		// the range pin panel's preview and selection as the controller holds them (pose-rest)
		let preview = js::to_json(&self.m.ctl.range_pin_preview);
		let selection = self.m.ctl.range_pin_selection.as_deref().map(Value::str).unwrap_or(Value::Null);
		let mut output = vec![("pending", Value::Bool(pending)), ("range", range), ("told", told), ("rangePinPreview", preview), ("rangePinSelection", selection)];
		// what a fix row press answered: Merge's counts, Fill's spec (tr-ik)
		output.extend(super::fix_rows::take_output());
		let receipt = Value::obj(vec![("ok", Value::Bool(true)), ("code", Value::Null), ("message", Value::Null), ("output", Value::obj(output))]);
		if Arc::ptr_eq(&self.before, &after) && !timeline.changed {
			return Outcome { receipt, root: None, changed: Vec::new() };
		}
		let (next, changed) = write_back(&self.root, &self.before, &after, &timeline);
		Outcome { receipt, root: Some(next), changed }
	}
}

/// Runs one Pose mode drag on the project document `root`: Pose mode opened on the active character at the
/// playhead, every solve through the motion domain, then the drag's end and Apply range when asked (`Editor`).
pub fn run_drag(root: &Value, drag: &Drag, opts: &RunOptions) -> Outcome {
	// a refused run before this one left no answer behind
	super::fix_rows::take_output();
	let mut editor = match Editor::open_as(root, opts, drag.fix_mode, &drag.targets, drag.opens_pose_mode()) {
		Ok(e) => e,
		Err(receipt) => return Outcome { receipt, root: None, changed: Vec::new() },
	};
	let refused = |receipt| Outcome { receipt, root: None, changed: Vec::new() };
	for s in &drag.solves {
		if let Err(receipt) = editor.solve(s) {
			return refused(receipt);
		}
	}
	if let Err(receipt) = editor.end_drag(drag.end, drag.apply) {
		return refused(receipt);
	}
	for a in &drag.after {
		let done = match a {
			After::Key => editor.key(),
			After::Breakdown(w) => editor.breakdown(*w),
			After::Control(c) => editor.control(c),
		};
		if let Err(receipt) = done {
			return refused(receipt);
		}
	}
	editor.outcome()
}

// ------------------------------------------------------------------------------------------------------------------
// Pose mode's Fill hand-over (shell/PoseKeyBar.jsx fill): the keyed frames as the authored spec motion.fill fills
// ------------------------------------------------------------------------------------------------------------------

/// pose-fill.js poseKeysSpec's Studio: the compiler skeleton of a model, and each keyed frame read off the active
/// character's rig posed there (motion owner poseRigAt).
struct StudioFill<'a> {
	m: &'a mut Motion,
	id: String,
}

impl crate::m::motion_pose_fill::PoseFillHost for StudioFill<'_> {
	fn skeleton_for(&mut self, model: &TVal) -> TVal {
		crate::m::motion3_rigs_index::skeleton_for(model.str())
	}
	fn channels_at(&mut self, f: f64, sk: &TVal, place: Option<[f64; 3]>) -> crate::trace::Res<TVal> {
		crate::m::domains_motion_pose_keys::pose_rig_at(&mut self.m.domain, &self.id, f);
		let rig = super::rigs::live_rig(&self.id).map(|(rig, ..)| rig);
		crate::m::motion_pose_fill::channels_of_rig(rig.as_ref(), sk, place)
	}
}

impl Editor {
	/// PoseKeyBar.jsx fill(): `poseKeysSpec({ entry, ikKeys, take, frameCount, poseRigAt })` for the active character,
	/// then the rig back at the playhead's pose. -> `{ spec, frames, keyed }`.
	pub fn fill_spec(&mut self, frame_count: Option<f64>) -> Result<Value, Value> {
		let id = self.active();
		let m = &mut self.m;
		caught(|| {
			let at = m.domain.host.tl_frame();
			let frame_count = frame_count.or_else(|| m.domain.host.tl_frame_count()).unwrap_or(0.0);
			let keys = m.domain.layer(&id).get("ikKeys").clone();
			let rows = m.domain.host.cast_rows();
			let entry = js::arr(&rows).iter().find(|r| r.get("id").str() == id).cloned().unwrap_or(TVal::Undef);
			let take = m.domain.motion_for(&id).map(|t| (*t).clone()).unwrap_or(TVal::Null);
			let made = crate::m::motion_pose_fill::pose_keys_spec(&mut StudioFill { m: &mut *m, id: id.clone() }, &entry, &keys, &take, frame_count);
			// back to the playhead's pose after reading the keyed frames (owner.project)
			crate::m::domains_motion_pose_keys::pose_rig_at(&mut m.domain, &id, at);
			made.map(|v| js::to_json(&v)).map_err(|t| ProtocolError::new(t.code.as_deref().unwrap_or("TARGET_NOT_READY"), t.message))
		})
	}
}

/// Pose mode's Fill hand-over on the project document `root`: the active character's keyed frames as the authored
/// motion spec (`{ spec, frames, keyed }` in the receipt's output). Edits nothing.
pub fn fill_spec(root: &Value, opts: &RunOptions, frame_count: Option<f64>) -> Outcome {
	let refused = |receipt| Outcome { receipt, root: None, changed: Vec::new() };
	let mut editor = match Editor::open_as(root, opts, false, &[], true) {
		Ok(e) => e,
		Err(receipt) => return refused(receipt),
	};
	match editor.fill_spec(frame_count) {
		Ok(output) => refused(Value::obj(vec![("ok", Value::Bool(true)), ("code", Value::Null), ("message", Value::Null), ("output", output)])),
		Err(receipt) => refused(receipt),
	}
}

// ------------------------------------------------------------------------------------------------------------------
// Send fixes (lane cast-fix): src/fix-send.js `readAt` and the chip's anchor, on the active character's live rig
// ------------------------------------------------------------------------------------------------------------------

/// What the live rig showed at a frame for one view of a fix (`readAt`): `capturePose(rig)` (POSE_BONES id -> Euler
/// [x, y, z] in radians, the delta from the bind), and every bone's local position and quaternion (what the picture
/// draws the rig with).
#[derive(Clone, Debug, PartialEq)]
pub struct FixPose {
	pub pose: Vec<(String, [f64; 3])>,
	pub bones: Vec<(String, [f64; 3], [f64; 4])>,
}

/// One fix island read (fix-send.js sendFixes): the pose without ("original") and with ("fixed") the fixes at the
/// island's frame, and where its first track's effector stands on the rig as the page shows it (`anchor`, world).
#[derive(Clone, Debug, PartialEq)]
pub struct FixRead {
	pub before: Option<FixPose>,
	pub after: Option<FixPose>,
	pub anchor: Option<[f64; 3]>,
}

impl Editor {
	/// fix-send.js `readAt(owner, id, rig, frame, view)` for both views, then the rig back at the playhead as the page
	/// shows it (`shown`: the fix view the page has on, "original" or "fixed") and the anchor read there (the JS read
	/// it after both reads had put the rig back).
	pub fn fix_read(&mut self, frame: f64, track: &str, shown: &str) -> Result<FixRead, Value> {
		let id = self.active();
		let m = &mut self.m;
		caught(|| {
			let set_view = |m: &mut Motion, view: &str| {
				if let Some((_, state)) = m.domain.host.ik_states().iter_mut().find(|(k, _)| *k == id) {
					js::set(state, "fixView", js::s(view));
				}
			};
			let read = |m: &mut Motion, view: &str| -> Option<FixPose> {
				set_view(m, view);
				crate::m::domains_motion_pose_keys::pose_rig_at(&mut m.domain, &id, frame)?;
				let (mut rig, ..) = super::rigs::live_rig(&id)?;
				let pose = crate::m::poses::capture_pose_rig(&mut rig);
				let bones = rig.nodes.iter().filter(|n| n.kind == crate::types::NodeKind::Bone).map(|n| (n.name.clone(), n.position, n.quaternion)).collect();
				Some(FixPose { pose, bones })
			};
			let before = read(m, "original");
			let after = read(m, "fixed");
			set_view(m, shown);
			let at = m.domain.host.tl_frame();
			crate::m::domains_motion_pose_keys::pose_rig_at(&mut m.domain, &id, at);
			// resolveIkRig: a chain's last bone, else the FK joint's bone
			let anchor = super::rigs::live_rig(&id).and_then(|(rig, ik, _)| {
				let bone = ik.chains.iter().find(|c| c.track == track).map(|c| c.bones[2]).or_else(|| ik.fk_joints.iter().find(|j| j.track == track).map(|j| j.bone))?;
				let w = rig.world.get(bone)?;
				Some([w[12], w[13], w[14]])
			});
			Ok(FixRead { before, after, anchor })
		})
	}
}

/// Send fixes' read of one island on the project document `root` (the active character and the playhead in `opts`):
/// `Editor::fix_read` with Pose mode open on the playhead. A refusal answers its receipt.
pub fn fix_read(root: &Value, opts: &RunOptions, frame: f64, track: &str, shown: &str) -> Result<FixRead, Value> {
	let mut editor = Editor::open_as(root, opts, false, &[], true)?;
	editor.fix_read(frame, track, shown)
}

#[cfg(test)]
mod fix_read_tests {
	use super::*;

	/// A character without a take stands in the default pose (poses.js DEFAULT_POSE) in both views when it has no
	/// fixes; the left hand's anchor is on its rig, at the hand.
	#[test]
	fn a_character_without_fixes_reads_the_same_pose_twice() {
		let root = cc_doc::json::parse(r#"{"scenes":{"activeSceneId":"s","scenes":[{"id":"s","stage":{"characters":[{"id":"a","model":"y-bot-tpose","x":0,"y":0,"z":0,"rot":0}]},"objects":[],"shotDocument":{"frameCount":24,"fps":24,"shots":[]}}]}}"#).unwrap();
		let read = fix_read(&root, &RunOptions { active: Some("a".into()), frame: 0.0 }, 0.0, "leftHand", "fixed").expect("Pose mode opens on the character");
		let (before, after) = (read.before.expect("the original view"), read.after.expect("the fixed view"));
		assert_eq!(before, after);
		let arm = before.pose.iter().find(|(id, _)| id == "lArm").map(|(_, e)| *e).expect("the left arm is a POSE_BONES joint");
		for (got, want) in arm.iter().zip([1.5632, 0.1164, -0.2889]) {
			assert!((got - want).abs() < 1e-3, "{arm:?}");
		}
		let hand = read.anchor.expect("the left hand's effector");
		assert!(hand.iter().all(|x| x.is_finite()) && hand[1] > 0.3 && hand[1] < 1.5, "{hand:?}");
	}
}
