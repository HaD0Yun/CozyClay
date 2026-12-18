//! Port of `src/domains/motion.js` (969 lines at 7ce50923), lane pose-domain: the motion domain (createMotionDomain)
//! and the IK editing controller's logic (useMotion without React).
//!
//! What the JS keeps as closures over `appContext` is split here into typed parts:
//! - [`MotionHost`]: what the page (later the kernel) gives the domain: rigs, the cast store, the IK states it shares
//!   with the viewport, the playhead, the toasts. pose-bind implements it.
//! - [`Lanes`]: every call into another lane's module (the codec, the take source, the IK core, range pins, drags),
//!   one method each, so the binding of those lanes happens in one place ([`CrateLanes`]).
//! - [`DocumentStore`]: `src/document-store.js` for the one slice the domain owns (`motion`), with its history.
//! - [`MotionDomain`]: createMotionDomain's state and functions.
//! - [`Motion`]: the domain, the controller and the motion commands together, the part that runs bus actions
//!   (`run`, gestures, bakeKey, keyAll): pose-bind's `pose` method drives this.
//! - [`Controller`]: useMotion's state and functions (Pose mode, drags, the pending whole-range edit, range pin drafts).
//!
//! Values the JS keeps as plain intent (rows, keys, pins) are `TVal`s, the trace's JS value, because the other lanes'
//! functions take and give them. Object identity the JS compares (`layer(id) !== pending.sourceLayer`, the motion a
//! preview was made on) is the identity of the stored slice: every write normalizes every row, so a row is a new object
//! exactly when the slice is.
#![allow(clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use std::sync::{Arc, Weak};

// ------------------------------------------------------------------------------------------------------------------
// JS value helpers
// ------------------------------------------------------------------------------------------------------------------

/// Small helpers for JS values (`TVal`): object spread, Map and Set by SameValueZero, `??`.
pub mod js {
	use crate::trace::TVal;

	pub fn obj(fields: Vec<(&str, TVal)>) -> TVal {
		TVal::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
	}
	pub fn s(text: &str) -> TVal {
		TVal::Str(text.to_string())
	}
	pub fn n(x: f64) -> TVal {
		TVal::Num(x)
	}
	/// `o[k] = v` on a plain object (a new key goes last, as in JS).
	pub fn set(o: &mut TVal, k: &str, v: TVal) {
		match o {
			TVal::Obj(f) | TVal::Inst(_, f) => {
				if let Some(slot) = f.iter_mut().find(|(key, _)| key == k) {
					slot.1 = v;
				} else {
					f.push((k.to_string(), v));
				}
			}
			_ => {}
		}
	}
	/// `delete o[k]`.
	pub fn remove(o: &mut TVal, k: &str) {
		if let TVal::Obj(f) = o {
			f.retain(|(key, _)| key != k);
		}
	}
	/// `{ ...a, ...b }`.
	pub fn spread(a: &TVal, b: &TVal) -> TVal {
		let mut out = match a {
			TVal::Obj(f) | TVal::Inst(_, f) => TVal::Obj(f.clone()),
			_ => TVal::Obj(Vec::new()),
		};
		if let TVal::Obj(f) | TVal::Inst(_, f) = b {
			for (k, v) in f {
				set(&mut out, k, v.clone());
			}
		}
		out
	}
	/// `{ ...a, k1: v1, ... }`.
	pub fn with(a: &TVal, fields: Vec<(&str, TVal)>) -> TVal {
		spread(a, &obj(fields))
	}
	/// `a ?? b`.
	pub fn or(a: &TVal, b: TVal) -> TVal {
		if a.is_nullish() {
			b
		} else {
			a.clone()
		}
	}
	pub fn arr(v: &TVal) -> &[TVal] {
		match v {
			TVal::Arr(a) | TVal::Set(a) => a,
			_ => &[],
		}
	}
	/// SameValueZero, as Map and Set keys compare.
	pub fn same_key(a: &TVal, b: &TVal) -> bool {
		match (a, b) {
			(TVal::Num(x), TVal::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
			_ => a == b,
		}
	}
	pub fn map_entries(m: &TVal) -> &[(TVal, TVal)] {
		match m {
			TVal::Map(e) => e,
			_ => &[],
		}
	}
	pub fn map_get<'a>(m: &'a TVal, k: &TVal) -> Option<&'a TVal> {
		map_entries(m).iter().find(|(key, _)| same_key(key, k)).map(|(_, v)| v)
	}
	pub fn map_get_mut<'a>(m: &'a mut TVal, k: &TVal) -> Option<&'a mut TVal> {
		match m {
			TVal::Map(e) => e.iter_mut().find(|(key, _)| same_key(key, k)).map(|(_, v)| v),
			_ => None,
		}
	}
	pub fn map_has(m: &TVal, k: &TVal) -> bool {
		map_get(m, k).is_some()
	}
	/// `map.set(k, v)`: an existing key keeps its place.
	pub fn map_set(m: &mut TVal, k: TVal, v: TVal) {
		if !matches!(m, TVal::Map(_)) {
			*m = TVal::Map(Vec::new());
		}
		if let TVal::Map(e) = m {
			if let Some(slot) = e.iter_mut().find(|(key, _)| same_key(key, &k)) {
				slot.1 = v;
			} else {
				e.push((k, v));
			}
		}
	}
	pub fn map_delete(m: &mut TVal, k: &TVal) -> bool {
		if let TVal::Map(e) = m {
			let before = e.len();
			e.retain(|(key, _)| !same_key(key, k));
			return e.len() != before;
		}
		false
	}
	pub fn set_add(set: &mut TVal, v: TVal) {
		if !matches!(set, TVal::Set(_)) {
			*set = TVal::Set(Vec::new());
		}
		if let TVal::Set(items) = set {
			if !items.iter().any(|x| same_key(x, &v)) {
				items.push(v);
			}
		}
	}
	/// `new Set([...state.keys.values()].flatMap(entry => [...entry.keys()]))`.
	pub fn tracked_of(keys: &TVal) -> TVal {
		let mut out = TVal::Set(Vec::new());
		for (_, entry) in map_entries(keys) {
			for (track, _) in map_entries(entry) {
				set_add(&mut out, track.clone());
			}
		}
		out
	}
	/// A JS number as a template literal writes it.
	pub fn num_text(x: f64) -> String {
		cc_doc::json::fmt_number(x)
	}
	/// `JSON.stringify` of a value made of plain parts (numbers as JS writes them).
	pub fn stringify(v: &TVal) -> String {
		let mut out = String::new();
		write(v, &mut out);
		out
	}
	fn write(v: &TVal, out: &mut String) {
		match v {
			TVal::Undef | TVal::Fn(_) => out.push_str("null"),
			TVal::Null | TVal::Cut | TVal::Opaque(_) => out.push_str("null"),
			TVal::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
			TVal::Num(x) => out.push_str(&if x.is_finite() { num_text(*x) } else { "null".to_string() }),
			TVal::Str(t) => out.push_str(&cc_doc::json::Value::Str(t.clone()).to_json()),
			TVal::Arr(a) | TVal::Set(a) => {
				out.push('[');
				for (i, x) in a.iter().enumerate() {
					if i > 0 {
						out.push(',');
					}
					write(x, out);
				}
				out.push(']');
			}
			TVal::Obj(f) | TVal::Inst(_, f) | TVal::Three(_, f) => {
				out.push('{');
				let mut first = true;
				for (k, x) in f {
					if matches!(x, TVal::Undef | TVal::Fn(_)) {
						continue;
					}
					if !first {
						out.push(',');
					}
					first = false;
					out.push_str(&cc_doc::json::Value::Str(k.clone()).to_json());
					out.push(':');
					write(x, out);
				}
				out.push('}');
			}
			TVal::V2(a) => write(&obj(vec![("x", n(a[0])), ("y", n(a[1]))]), out),
			TVal::V3(a) => write(&obj(vec![("x", n(a[0])), ("y", n(a[1])), ("z", n(a[2]))]), out),
			TVal::V4(a) | TVal::Quat(a) => write(&obj(vec![("x", n(a[0])), ("y", n(a[1])), ("z", n(a[2])), ("w", n(a[3]))]), out),
			TVal::Map(_) => out.push_str("{}"),
			TVal::Euler(..) | TVal::M3(_) | TVal::M4(_) | TVal::Color(_) | TVal::Box3(..) | TVal::Node(_) | TVal::Typed(..) => out.push_str("{}"),
		}
	}
	/// A value from a JSON document.
	pub fn from_json(v: &cc_doc::json::Value) -> TVal {
		use cc_doc::json::Value;
		match v {
			Value::Null => TVal::Null,
			Value::Bool(b) => TVal::Bool(*b),
			Value::Num(x) => TVal::Num(*x),
			Value::Str(t) => TVal::Str(t.clone()),
			Value::Arr(a) => TVal::Arr(a.iter().map(from_json).collect()),
			Value::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), from_json(x))).collect()),
		}
	}
	/// A plain value as JSON (Maps, vectors and the like as JSON.stringify writes them).
	pub fn to_json(v: &TVal) -> cc_doc::json::Value {
		cc_doc::json::parse(&stringify(v)).unwrap_or(cc_doc::json::Value::Null)
	}
}

// ------------------------------------------------------------------------------------------------------------------
// Errors and receipts
// ------------------------------------------------------------------------------------------------------------------

/// A `StudioProtocolError` (studio-agent-protocol.js): a refusal with its code and the words a model or a user reads.
/// `ui` is the locale's words when they differ (character-kind.js refuseRigOnly's uiMessage).
#[derive(Clone, Debug, PartialEq)]
pub struct ProtocolError {
	pub code: String,
	pub message: String,
	pub ui: Option<String>,
}

impl ProtocolError {
	pub fn new(code: &str, message: impl Into<String>) -> ProtocolError {
		ProtocolError { code: code.to_string(), message: message.into(), ui: None }
	}
}

pub type PResult<T> = Result<T, ProtocolError>;

/// `fail(code, message)` (commands/shared.js).
pub fn fail<T>(code: &str, message: impl Into<String>) -> PResult<T> {
	Err(ProtocolError::new(code, message))
}

// ------------------------------------------------------------------------------------------------------------------
// The host: what appContext gives the domain
// ------------------------------------------------------------------------------------------------------------------

/// What the Studio page (later the kernel) gives the motion domain and its controller: `appContext.shared`, the cast
/// store, the toasts. A rig is named by its character id; `rig_ref` is its identity (a reloaded rig has a new one).
pub trait MotionHost {
	/// `ko(en, ko, zh)` (locale.js): the page's language picks.
	fn ko(&self, en: &str, _ko: &str, _zh: Option<&str>) -> String {
		en.to_string()
	}
	/// A toast (`appContext.notify`).
	fn notify(&mut self, _text: &str) {}
	/// `appContext.live.state?.timeline.currentFrame ?? 0`.
	fn current_frame(&self) -> f64;
	/// `shared.tlFrame`, the playhead.
	fn tl_frame(&self) -> f64 {
		self.current_frame()
	}
	fn set_tl_frame(&mut self, _frame: f64) {}
	/// `shared.tlFrameCount`.
	fn tl_frame_count(&self) -> Option<f64> {
		None
	}
	fn tl_fps(&self) -> f64 {
		24.0
	}
	/// `shared.frameCountRef.current`.
	fn frame_count(&self) -> f64 {
		self.tl_frame_count().unwrap_or(1.0)
	}
	fn set_tl_playing(&mut self, _playing: bool) {}
	/// playback.js advancePlayback.
	fn advance_playback(&mut self, _steps: f64) {}
	/// `shared.rigs[id]`, as the lanes read a rig.
	fn rig(&self, id: &str) -> Option<TVal>;
	/// The ids of `shared.rigs`, in its order.
	fn rig_ids(&self) -> Vec<String>;
	/// The identity of `shared.rigs[id]` (None: no rig).
	fn rig_ref(&self, id: &str) -> Option<String> {
		self.rig(id).map(|_| id.to_string())
	}
	/// `shared.activeRig`'s identity.
	fn active_rig_ref(&self) -> Option<String> {
		self.active_char_id().and_then(|id| self.rig_ref(&id))
	}
	/// `shared.snapshotExportRig(rigs[id])`.
	fn snapshot_export_rig(&mut self, _id: &str) -> TVal {
		TVal::Null
	}
	/// `shared.restoreExportRig(image)`.
	fn restore_export_rig(&mut self, _image: &TVal) {}
	/// `shared.poseMemberAtFrame(rig, motion, ikState, frame, blend)`.
	fn pose_member_at_frame(&mut self, _rig_id: &str, _motion: Option<&TVal>, _state: Option<&TVal>, _frame: f64, _blend: Option<f64>) {}
	/// character-playback.js playTakeFrame(rig, take, frame).
	fn play_take_frame(&mut self, _rig_id: &str, _take: &TVal, _frame: f64) {}
	/// character-rig.js registerCastRigs(entries): imported rigs register before their takes compile.
	fn register_cast_rigs(&mut self, entries: &TVal) -> TVal {
		entries.clone()
	}
	/// `appContext.storeDomain('cast').read()`.
	fn cast_rows(&self) -> TVal;
	/// cast.publishMotion(id, take).
	fn publish_motion(&mut self, _id: &str, _take: Option<&Arc<TVal>>) {}
	/// cast.publishPlacement(id, rows).
	fn publish_placement(&mut self, _id: &str, _rows: &TVal) {}
	/// cast.syncTimeline().
	fn sync_timeline(&mut self) {}
	/// `shared.motionFullRef.current.set(id, take)` / delete.
	fn set_motion_full(&mut self, _id: &str, _take: Option<&Arc<TVal>>) {}
	/// `shared.bufferRef.current = { ...buffer, motion, ik }` (ik: the live IK state).
	fn set_buffer(&mut self, _motion: Option<&Arc<TVal>>) {}
	/// `shared.ikStatesRef.current`: the IK state of each character, in insertion order.
	fn ik_states(&mut self) -> &mut Vec<(String, TVal)>;
	/// Which stored state `shared.ikStateRef.current` is (None: App's own state, not in the map yet).
	fn live_ik_id(&self) -> Option<String>;
	fn set_live_ik_id(&mut self, id: String);
	/// `shared.ikStateRef.current` while it is App's own state (live_ik_id is None).
	fn detached_live_ik(&mut self) -> &mut TVal;
	/// `shared.loadedLayerCharRef.current`.
	fn loaded_layer(&self) -> Option<String>;
	fn set_loaded_layer(&mut self, id: Option<String>);
	/// `shared.activeChar?.id`.
	fn active_char_id(&self) -> Option<String>;
	/// `shared.characters` (the cast entries with their session motion).
	fn characters(&self) -> TVal {
		self.cast_rows()
	}
	/// `shared.storeRef?.current?.objects ?? shared.sceneObjects`.
	fn store_objects(&self) -> TVal {
		self.scene_objects()
	}
	/// `shared.sceneObjects`.
	fn scene_objects(&self) -> TVal {
		TVal::Arr(Vec::new())
	}
	/// `shared.attachFrameRef?.current?.(characterId, bone, new Matrix4())`.
	fn attach_frame(&self, _character_id: &str, _bone: Option<&str>) -> Option<M4> {
		None
	}
	/// character-kind.js refuseRigOnly(character, feature): TARGET_NOT_READY for a capsule figure or an imported
	/// character (the rig registry knows which models are imported), with the English words and the locale's `ui`.
	fn refuse_rig_only(&self, character: &TVal, feature: &str) -> PResult<()>;
	/// scenes.js isProxyFigure(entry).
	fn is_proxy_figure(&self, entry: &TVal) -> bool {
		matches!(entry.get("model"), TVal::Str(m) if m == "proxy-figure")
	}
	/// character-name.js CHARACTER_MODEL_LABELS[model]: the body's label in the page's language and launch look
	/// (None: the model has no label).
	fn model_label(&self, model: &str) -> Option<String>;
	/// character-name.js characterName(character): its subject, else "<model label> <id suffix>".
	fn character_name(&self, character: &TVal) -> String {
		if let TVal::Str(s) = character.get("subject") {
			if !s.trim().is_empty() {
				return s.trim().to_string();
			}
		}
		let id = match character.get("id") {
			TVal::Str(s) => s.as_str(),
			_ => "",
		};
		let model = match character.get("model") {
			TVal::Str(m) => self.model_label(m),
			_ => None,
		};
		let label = model.unwrap_or_else(|| match character.get("rigImport").get("name") {
			v if v.is_nullish() => "Character".to_string(),
			v => js_text(v),
		});
		// char-3 -> "3", character-mf2k-4 -> "mf2k-4"; any other id is kept whole
		let short = id.strip_prefix("char-").or_else(|| id.strip_prefix("character-")).unwrap_or(id);
		format!("{label} {short}").trim().to_string()
	}
	/// `shared.castMemberOf(id)` (refuses a character not in the scene).
	fn cast_member_of(&self, id: &str) -> PResult<TVal> {
		let rows = self.cast_rows();
		js::arr(&rows).iter().find(|r| r.get("id").str() == id).cloned().ok_or_else(|| ProtocolError::new("STALE_TARGET", format!("Character {id} is not in this scene.")))
	}
	/// app-stage.jsx REST_BONES.
	fn rest_bones(&self) -> TVal {
		TVal::Obj(Vec::new())
	}
	/// `shared.readStudioState()`: { frameCount, characters, activeCharacterId, ... }.
	fn read_studio_state(&self) -> TVal;
	/// app-stage.jsx hierarchyIdForIkFocus(focus, row id) and setSelectedHierarchyId.
	fn select_ik_focus(&mut self, _focus: &TVal) {}
	/// The pose of a camera: "poser", "editor" or "shot" ({ position, quaternion, yaw, pitch }), or null.
	fn camera(&self, _which: &str) -> TVal {
		TVal::Null
	}
	/// Puts the poser camera on a pose (position, quaternion, rotation order YXZ, the poser look's yaw and pitch).
	fn set_poser_camera(&mut self, _pose: &TVal) {}
	/// `shared.lookThroughShot`.
	fn look_through_shot(&self) -> bool {
		false
	}
	/// studioActionDeclaration(id) (studio-actions.js): the declarations of character.setIkKey, removeIkKey, clearIkKeys.
	fn studio_action_declaration(&self, id: &str) -> cc_doc::json::Value;
	/// `shared.ikBodyDragRef.current`.
	fn ik_body_drag(&self) -> bool {
		false
	}
	fn set_ik_body_drag(&mut self, _on: bool) {}
}

// ------------------------------------------------------------------------------------------------------------------
// The other lanes
// ------------------------------------------------------------------------------------------------------------------

/// A world matrix of a scene object at a frame (range-pin-object-transform.js with the attach frame).
pub type ObjectMatrix<'a> = &'a mut dyn FnMut(&str, f64) -> Option<M4>;

/// Every call the motion domain and its controller make into another lane's module (PORT-pose.md, calls across
/// lanes), in the JS's terms. [`CrateLanes`] binds them to the cc-pose modules.
pub trait Lanes {
	// domains/motion/motion-intent-codec.js (pose-take)
	fn same_motion_intent(&self, a: &TVal, b: &TVal) -> bool;
	fn empty_motion_layer(&self, id: &str) -> TVal;
	fn encode_motion_keys(&self, keys: &TVal) -> TVal;
	fn decode_motion_keys(&self, rows: &TVal) -> TVal;
	fn clone_range_pin(&self, pin: &TVal) -> TVal;
	fn encode_range_pins(&self, pins: &TVal) -> TVal;
	fn decode_range_pins(&self, rows: &TVal) -> TVal;
	fn encode_range_pin_residuals(&self, values: &TVal) -> TVal;
	fn decode_range_pin_residuals(&self, rows: &TVal) -> TVal;
	// domains/motion/take-source.js, motion3/take-baked.js, motion3/take-edit.js (pose-take)
	fn take_source(&self, take: &TVal, scene_objects: &TVal) -> TVal;
	fn normalize_take_source(&self, value: &TVal) -> TVal;
	/// May throw (the JS warns and goes on).
	fn compile_take_source(&self, source: &TVal) -> Result<TVal, String>;
	fn render_take_edit(&self, take: &TVal) -> TVal;
	fn apply_baked(&self, take: &TVal) -> TVal;
	// commands/motion-timing.js (pose-take)
	fn register_timing(&self, registry: &mut crate::m::commands_motion::Registry);
	fn timing_declarations(&self) -> Vec<cc_doc::json::Value>;
	// domains/motion/motion-range-pin-rules.js (pose-take)
	fn ensure_range_pin_state(&self, state: &mut TVal);
	fn range_pin_conflict_frames(&self, draft: &TVal, state: &TVal) -> TVal;
	fn overlapping_range_pin(&self, draft: &TVal, state: &TVal) -> TVal;
	fn range_pin_overlap_message(&self, pin: &TVal) -> String;
	fn same_range_pin_preview(&self, a: &TVal, b: &TVal) -> bool;
	// domains/motion/fix-islands.js (pose-take): true when the drag became a fix island
	fn bake_fix_island(&self, motion: &mut Motion, take: &Arc<TVal>, drag: &TVal, preimage: &TVal) -> bool;
	// motion/fix-keys.js (pose-ik)
	fn convert_band_keys(&self, rows: &TVal, last: f64) -> TVal;
	// motion/ik.js (pose-ik)
	fn create_ik_state(&self) -> TVal;
	fn resolve_ik_rig(&self, rig: &TVal) -> TVal;
	fn ik_touch(&self, state: &mut TVal, track: &str);
	fn ik_keyframes(&self, state: &TVal) -> Vec<f64>;
	fn ik_remove_keyframe(&self, state: &mut TVal, frame: f64);
	fn ik_seed_targets(&self, chains: &TVal, state: &mut TVal);
	fn ik_bake_keyframe(&self, chains: &TVal, state: &mut TVal, frame: f64, fk_joints: &TVal);
	fn ik_evaluate(&self, chains: &TVal, state: &TVal, frame: f64, fk_joints: &TVal, blend: f64);
	fn ik_plant_feet(&self, chains: &TVal, state: &mut TVal);
	fn ik_solve_planted_feet(&self, chains: &TVal, state: &mut TVal);
	fn apply_body_contact(&self, chains: &TVal, fk_joints: &TVal, floor_y: f64, skip_feet: bool) -> bool;
	fn solve_effector_swing(&self, chain: &TVal, axis: V3, angle: f64, start_quat: Q, start_parent_quat: Q);
	fn solve_swing_angle(&self, joint: &TVal, axis: V3, angle: f64, start_quat: Q, start_parent_quat: Q);
	fn solve_hips_translate(&self, joint: &TVal, world_delta: V3, start_local_pos: V3);
	fn solve_hips_translate_to_floor(&self, joint: &TVal, world_delta: V3, start_local_pos: V3, floor_y: f64, contact_heights: &TVal, contact_radii: &TVal);
	/// MID_TRACKS: the chain a mid track (elbow, knee) belongs to.
	fn mid_track_chain(&self, track: &str) -> Option<String>;
	// motion/ik-drag.js (pose-drag)
	fn ik_drag_record(&self, current: &TVal, frame: f64) -> TVal;
	fn ik_drag_touch(&self, state: &mut TVal, record: &mut TVal, id: &str);
	/// clampDragTarget({ kind, trackId, targetWorld, bodyContact, chains, record, bypass, open }).
	fn clamp_drag_target(&self, args: &TVal) -> V3;
	fn solve_drag_target(&self, kind: &str, chain: &TVal, target: V3);
	/// chainsChangedBy(chains, write): the chain ids the write moved.
	fn chains_changed_by(&self, chains: &TVal, write: &mut dyn FnMut()) -> Vec<String>;
	fn bake_ik_drag_key(&self, chains: &TVal, fk_joints: &TVal, frame: f64, ids: &TVal, apply_raw: Option<&mut dyn FnMut(&TVal, f64)>) -> TVal;
	fn bake_ik_drag_range(&self, chains: &TVal, fk_joints: &TVal, entry: &TVal, start: f64, end: f64, ids: &TVal, apply_raw: &mut dyn FnMut(&TVal, f64)) -> TVal;
	// motion/physics-review.js (pose-drag)
	fn copy_physics_keys(&self, keys: &TVal) -> TVal;
	// motion/range-pin.js, range-pin-object-transform.js (pose-drag)
	fn normalize_range_pin(&self, spec: &TVal, clip_frames: f64) -> PResult<TVal>;
	fn range_pin_tracks(&self, pin: &TVal) -> Vec<String>;
	fn remove_range_pin_keys(&self, state: &mut TVal, pin_id: &str) -> f64;
	fn range_pin_target_world(&self, pin: &TVal, frame: f64, object_world_matrix: Option<ObjectMatrix>) -> V3;
	/// captureRangePinTarget({ chains, track, frame, applyFrame, space, objectId, objectWorldMatrix }).
	fn capture_range_pin_target(&self, chains: &TVal, track: &str, frame: f64, apply_frame: &mut dyn FnMut(f64), space: &str, object_id: Option<&str>, object_world_matrix: Option<ObjectMatrix>) -> PResult<TVal>;
	/// applyRangePin({ ...resolved, ikState, pin, objectWorldMatrix, applyRaw, applyLayer }): { entries, residuals }.
	fn apply_range_pin(&self, resolved: &TVal, state: &mut TVal, pin: &TVal, object_world_matrix: ObjectMatrix, apply_raw: &mut dyn FnMut(f64), apply_layer: &mut dyn FnMut(f64)) -> PResult<TVal>;
	fn range_pin_object_matrix_at(&self, object: &TVal, frame: f64, frame_count: f64, fps: f64) -> M4;
	// motion/ik-key-json.js, motion/placement-keys.js, poses.js, motion/fingers.js (pose-rig)
	fn ik_key_json(&self, entry: &TVal) -> TVal;
	fn ik_track_key_from_json(&self, key: &TVal) -> TVal;
	fn placement_rows(&self, ik_keys: &TVal) -> TVal;
	fn placement_track_key(&self, placement: &TVal) -> TVal;
	fn default_pose(&self) -> TVal;
	/// poses.js POSE_BONES ids (checkPoseBones).
	fn pose_bone_ids(&self) -> Vec<String>;
	fn restore_bind_positions(&self, rig: &TVal);
	fn apply_pose(&self, rig: &TVal, bones: &TVal);
	fn apply_hips_offset(&self, rig: &TVal, root_y: f64);
	fn rest_fingers(&self, fk_joints: &TVal);
	fn fingers_of(&self, fk_joints: &TVal) -> TVal;
	fn solve_finger_gesture(&self, finger: &TVal, target: &TVal, touch: &mut dyn FnMut(&str)) -> TVal;
	// ik-camera.js (pose-ghosts)
	fn choose_ik_entry_pose(&self, args: &TVal) -> TVal;
}

/// The placement track's id (motion/placement-keys.js PLACEMENT_TRACK).
pub const PLACEMENT_TRACK: &str = "placement";

/// Runs another lane's function; while it is still a stub (`todo!`) inside a trace check, answers with what the JS
/// call recorded (src/trace.rs answer). Outside a trace check a stub stays a stub.
fn via<T>(function: &str, call: impl FnOnce() -> T, from: impl FnOnce(TVal) -> T) -> T {
	match std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)) {
		Ok(v) => v,
		Err(p) => {
			let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
			if msg.contains("not yet implemented") {
				if let Some(v) = trace::answer(function) {
					return from(v);
				}
			}
			std::panic::resume_unwind(p)
		}
	}
}

/// The cc-pose modules of the other lanes, as their stubs type them today. A lane that retypes a function another
/// lane calls keeps its signature (PORT-pose.md); where the JS passes a callback the stub's `TVal` cannot carry, the
/// binding waits for that lane's typed form and says so.
pub struct CrateLanes;

macro_rules! waits {
	($what:expr) => {
		todo!(concat!("pose-domain waits for ", $what, " to take a Rust callback"))
	};
}

impl Lanes for CrateLanes {
	fn same_motion_intent(&self, a: &TVal, b: &TVal) -> bool {
		use super::domains_motion_motion_intent_codec as c;
		via("domains/motion/motion-intent-codec.js#sameMotionIntent", || c::same_motion_intent(a, b), |v| v.truthy())
	}
	fn empty_motion_layer(&self, id: &str) -> TVal {
		use super::domains_motion_motion_intent_codec as c;
		via("domains/motion/motion-intent-codec.js#emptyMotionLayer", || c::empty_motion_layer(id), |v| v)
	}
	fn encode_motion_keys(&self, keys: &TVal) -> TVal {
		use super::domains_motion_motion_intent_codec as c;
		via("domains/motion/motion-intent-codec.js#encodeMotionKeys", || c::encode_motion_keys(keys), |v| v)
	}
	fn decode_motion_keys(&self, rows: &TVal) -> TVal {
		use super::domains_motion_motion_intent_codec as c;
		via("domains/motion/motion-intent-codec.js#decodeMotionKeys", || c::decode_motion_keys(rows), |v| v)
	}
	fn clone_range_pin(&self, pin: &TVal) -> TVal {
		super::domains_motion_motion_intent_codec::clone_range_pin(pin)
	}
	fn encode_range_pins(&self, pins: &TVal) -> TVal {
		use super::domains_motion_motion_intent_codec as c;
		via("domains/motion/motion-intent-codec.js#encodeRangePins", || c::encode_range_pins(pins), |v| v)
	}
	fn decode_range_pins(&self, rows: &TVal) -> TVal {
		use super::domains_motion_motion_intent_codec as c;
		via("domains/motion/motion-intent-codec.js#decodeRangePins", || c::decode_range_pins(rows), |v| v)
	}
	fn encode_range_pin_residuals(&self, values: &TVal) -> TVal {
		use super::domains_motion_motion_intent_codec as c;
		via("domains/motion/motion-intent-codec.js#encodeRangePinResiduals", || c::encode_range_pin_residuals(values), |v| v)
	}
	fn decode_range_pin_residuals(&self, rows: &TVal) -> TVal {
		use super::domains_motion_motion_intent_codec as c;
		via("domains/motion/motion-intent-codec.js#decodeRangePinResiduals", || c::decode_range_pin_residuals(rows), |v| v)
	}
	fn take_source(&self, take: &TVal, scene_objects: &TVal) -> TVal {
		use super::domains_motion_take_source as t;
		via("domains/motion/take-source.js#takeSource", || t::take_source(take, scene_objects), |v| v)
	}
	fn normalize_take_source(&self, value: &TVal) -> TVal {
		use super::domains_motion_take_source as t;
		via("domains/motion/take-source.js#normalizeTakeSource", || t::normalize_take_source(value), |v| v)
	}
	fn compile_take_source(&self, source: &TVal) -> Result<TVal, String> {
		use super::domains_motion_take_source as t;
		Ok(via("domains/motion/take-source.js#compileTakeSource", || t::compile_take_source(source), |v| v))
	}
	fn render_take_edit(&self, take: &TVal) -> TVal {
		use super::motion3_take_edit as t;
		via("motion3/take-edit.js#renderTakeEdit", || t::render_take_edit(take), |v| v)
	}
	fn apply_baked(&self, take: &TVal) -> TVal {
		use super::motion3_take_baked as t;
		via("motion3/take-baked.js#applyBaked", || t::apply_baked(take), |v| v)
	}
	fn register_timing(&self, registry: &mut crate::m::commands_motion::Registry) {
		crate::bind::timing::register(registry)
	}
	fn timing_declarations(&self) -> Vec<cc_doc::json::Value> {
		crate::bind::timing::declarations()
	}
	fn ensure_range_pin_state(&self, state: &mut TVal) {
		let next = super::domains_motion_motion_range_pin_rules::ensure_range_pin_state(state);
		if !next.is_nullish() {
			*state = next;
		}
	}
	fn range_pin_conflict_frames(&self, draft: &TVal, state: &TVal) -> TVal {
		super::domains_motion_motion_range_pin_rules::range_pin_conflict_frames(draft, state)
	}
	fn overlapping_range_pin(&self, draft: &TVal, state: &TVal) -> TVal {
		super::domains_motion_motion_range_pin_rules::overlapping_range_pin(draft, state)
	}
	fn range_pin_overlap_message(&self, pin: &TVal) -> String {
		super::domains_motion_motion_range_pin_rules::range_pin_overlap_message(pin).str().to_string()
	}
	fn same_range_pin_preview(&self, a: &TVal, b: &TVal) -> bool {
		super::domains_motion_motion_range_pin_rules::same_range_pin_preview(a, b).truthy()
	}
	fn bake_fix_island(&self, _motion: &mut Motion, _take: &Arc<TVal>, _drag: &TVal, _preimage: &TVal) -> bool {
		waits!("domains/motion/fix-islands.js bakeFixIsland (pose-take)")
	}
	fn convert_band_keys(&self, rows: &TVal, last: f64) -> TVal {
		use super::motion_fix_keys as f;
		via("motion/fix-keys.js#convertBandKeys", || f::convert_band_keys(rows, last), |v| v)
	}
	fn create_ik_state(&self) -> TVal {
		crate::bind::tv::create_ik_state()
	}
	fn resolve_ik_rig(&self, rig: &TVal) -> TVal {
		crate::bind::tv::resolve_ik_rig(rig)
	}
	fn ik_touch(&self, state: &mut TVal, track: &str) {
		crate::bind::tv::ik_touch(state, track)
	}
	fn ik_keyframes(&self, state: &TVal) -> Vec<f64> {
		crate::bind::tv::ik_keyframes(state)
	}
	fn ik_remove_keyframe(&self, state: &mut TVal, frame: f64) {
		crate::bind::tv::ik_remove_keyframe(state, frame)
	}
	fn ik_seed_targets(&self, chains: &TVal, state: &mut TVal) {
		crate::bind::tv::ik_seed_targets(chains, state)
	}
	fn ik_bake_keyframe(&self, chains: &TVal, state: &mut TVal, frame: f64, fk_joints: &TVal) {
		crate::bind::tv::ik_bake_keyframe(chains, state, frame, fk_joints, &TVal::Undef, &TVal::Undef, &TVal::Undef)
	}
	// The calls below change a rig's bones in place. A `TVal` rig is a value: the change cannot reach the caller's
	// rig, so they wait for the rig host (PORT-pose.md, pose-bind) instead of answering as if they had posed it.
	fn ik_evaluate(&self, _chains: &TVal, _state: &TVal, _frame: f64, _fk_joints: &TVal, _blend: f64) {
		waits!("motion/ik.js ikEvaluate on a host rig (pose-bind)")
	}
	fn ik_plant_feet(&self, _chains: &TVal, _state: &mut TVal) {
		waits!("motion/ik.js ikPlantFeet on a host rig (pose-bind)")
	}
	fn ik_solve_planted_feet(&self, _chains: &TVal, _state: &mut TVal) {
		waits!("motion/ik.js ikSolvePlantedFeet on a host rig (pose-bind)")
	}
	fn apply_body_contact(&self, _chains: &TVal, _fk_joints: &TVal, _floor_y: f64, _skip_feet: bool) -> bool {
		waits!("motion/ik.js applyBodyContact on a host rig (pose-bind)")
	}
	fn solve_effector_swing(&self, _chain: &TVal, _axis: V3, _angle: f64, _start_quat: Q, _start_parent_quat: Q) {
		waits!("motion/ik.js solveEffectorSwing on a host rig (pose-bind)")
	}
	fn solve_swing_angle(&self, _joint: &TVal, _axis: V3, _angle: f64, _start_quat: Q, _start_parent_quat: Q) {
		waits!("motion/ik.js solveSwingAngle on a host rig (pose-bind)")
	}
	fn solve_hips_translate(&self, _joint: &TVal, _world_delta: V3, _start_local_pos: V3) {
		waits!("motion/ik.js solveHipsTranslate on a host rig (pose-bind)")
	}
	fn solve_hips_translate_to_floor(&self, _joint: &TVal, _world_delta: V3, _start_local_pos: V3, _floor_y: f64, _contact_heights: &TVal, _contact_radii: &TVal) {
		waits!("motion/ik.js solveHipsTranslateToFloor on a host rig (pose-bind)")
	}
	fn mid_track_chain(&self, track: &str) -> Option<String> {
		// motion/ik.js MID_TRACKS (pose-ik exports the table; its chain names are these)
		[("leftElbow", "leftHand"), ("rightElbow", "rightHand"), ("leftKnee", "leftFoot"), ("rightKnee", "rightFoot")].iter().find(|(m, _)| *m == track).map(|(_, c)| c.to_string())
	}
	fn ik_drag_record(&self, current: &TVal, frame: f64) -> TVal {
		use super::motion_ik_drag as d;
		d::ik_drag_record(d::DragRecord::from_tval(current), frame).to_tval()
	}
	fn ik_drag_touch(&self, state: &mut TVal, record: &mut TVal, id: &str) {
		use super::motion_ik_drag as d;
		let mut r = d::DragRecord::from_tval(record);
		d::ik_drag_touch(state, r.as_mut(), id);
		if let Some(r) = r {
			*record = r.to_tval();
		}
	}
	fn clamp_drag_target(&self, _args: &TVal) -> V3 {
		waits!("motion/ik-drag.js clampDragTarget on a host rig (pose-bind)")
	}
	fn solve_drag_target(&self, _kind: &str, _chain: &TVal, _target: V3) {
		waits!("motion/ik-drag.js solveDragTarget on a host rig (pose-bind)")
	}
	fn chains_changed_by(&self, _chains: &TVal, _write: &mut dyn FnMut()) -> Vec<String> {
		waits!("motion/ik-drag.js chainsChangedBy (pose-drag)")
	}
	fn bake_ik_drag_key(&self, _chains: &TVal, _fk_joints: &TVal, _frame: f64, _ids: &TVal, _apply_raw: Option<&mut dyn FnMut(&TVal, f64)>) -> TVal {
		waits!("motion/ik-drag.js bakeIkDragKey (pose-drag)")
	}
	fn bake_ik_drag_range(&self, _chains: &TVal, _fk_joints: &TVal, _entry: &TVal, _start: f64, _end: f64, _ids: &TVal, _apply_raw: &mut dyn FnMut(&TVal, f64)) -> TVal {
		waits!("motion/ik-drag.js bakeIkDragRange (pose-drag)")
	}
	fn copy_physics_keys(&self, keys: &TVal) -> TVal {
		super::motion_physics_review::copy_physics_keys(keys)
	}
	fn normalize_range_pin(&self, spec: &TVal, clip_frames: f64) -> PResult<TVal> {
		super::motion_range_pin::normalize_range_pin(spec, &js::obj(vec![("clipFrames", js::n(clip_frames))])).map_err(|t| ProtocolError::new(t.code.as_deref().unwrap_or(&t.name), t.message))
	}
	fn range_pin_tracks(&self, pin: &TVal) -> Vec<String> {
		js::arr(&super::motion_range_pin::range_pin_tracks(pin)).iter().map(|t| t.str().to_string()).collect()
	}
	fn remove_range_pin_keys(&self, state: &mut TVal, pin_id: &str) -> f64 {
		super::motion_range_pin::remove_range_pin_keys(state, pin_id)
	}
	fn range_pin_target_world(&self, _pin: &TVal, _frame: f64, _object_world_matrix: Option<ObjectMatrix>) -> V3 {
		waits!("motion/range-pin.js rangePinTargetWorld (pose-drag)")
	}
	fn capture_range_pin_target(&self, _chains: &TVal, _track: &str, _frame: f64, _apply_frame: &mut dyn FnMut(f64), _space: &str, _object_id: Option<&str>, _object_world_matrix: Option<ObjectMatrix>) -> PResult<TVal> {
		waits!("motion/range-pin.js captureRangePinTarget (pose-drag)")
	}
	fn apply_range_pin(&self, _resolved: &TVal, _state: &mut TVal, _pin: &TVal, _object_world_matrix: ObjectMatrix, _apply_raw: &mut dyn FnMut(f64), _apply_layer: &mut dyn FnMut(f64)) -> PResult<TVal> {
		waits!("motion/range-pin.js applyRangePin (pose-drag)")
	}
	fn range_pin_object_matrix_at(&self, object: &TVal, frame: f64, frame_count: f64, fps: f64) -> M4 {
		let mut out = IDENTITY;
		super::range_pin_object_transform::range_pin_object_matrix_at(object, frame, &js::obj(vec![("frameCount", js::n(frame_count)), ("fps", js::n(fps))]), &mut out)
	}
	fn ik_key_json(&self, entry: &TVal) -> TVal {
		super::motion_ik_key_json::ik_key_json(entry)
	}
	fn ik_track_key_from_json(&self, key: &TVal) -> TVal {
		super::motion_ik_key_json::ik_track_key_from_json(key)
	}
	fn placement_rows(&self, ik_keys: &TVal) -> TVal {
		use super::motion_placement_keys as p;
		via("motion/placement-keys.js#placementRows", || p::placement_rows(ik_keys), |v| v)
	}
	fn placement_track_key(&self, placement: &TVal) -> TVal {
		super::motion_placement_keys::placement_track_key(placement)
	}
	fn default_pose(&self) -> TVal {
		js::from_json(&super::poses::default_pose())
	}
	fn pose_bone_ids(&self) -> Vec<String> {
		super::poses::POSE_BONES.iter().map(|(id, _)| id.to_string()).collect()
	}
	fn restore_bind_positions(&self, rig: &TVal) {
		let _ = super::poses::restore_bind_positions(rig);
	}
	fn apply_pose(&self, rig: &TVal, bones: &TVal) {
		let _ = super::poses::apply_pose(rig, bones);
	}
	fn apply_hips_offset(&self, rig: &TVal, root_y: f64) {
		let _ = super::poses::apply_hips_offset(rig, root_y);
	}
	fn rest_fingers(&self, fk_joints: &TVal) {
		let _ = super::motion_fingers::rest_fingers(fk_joints);
	}
	fn fingers_of(&self, fk_joints: &TVal) -> TVal {
		super::motion_fingers::fingers_of(fk_joints)
	}
	fn solve_finger_gesture(&self, _finger: &TVal, _target: &TVal, _touch: &mut dyn FnMut(&str)) -> TVal {
		waits!("motion/fingers.js solveFingerGesture (pose-rig)")
	}
	fn choose_ik_entry_pose(&self, args: &TVal) -> TVal {
		super::ik_camera::choose_ik_entry_pose(args)
	}
}

// ------------------------------------------------------------------------------------------------------------------
// The document store (document-store.js, history.js) for the motion slice
// ------------------------------------------------------------------------------------------------------------------

/// history.js HISTORY_LIMIT.
pub const HISTORY_LIMIT: usize = 50;

/// One history entry: the id of the action that made it (null for the first) and the slice after it.
#[derive(Clone, Debug)]
pub struct HistoryEntry {
	pub history_entry_id: Option<String>,
	pub snapshot: Arc<TVal>,
}

/// history.js: { past, present, future }.
#[derive(Clone, Debug)]
pub struct History {
	pub past: Vec<HistoryEntry>,
	pub present: HistoryEntry,
	pub future: Vec<HistoryEntry>,
}

/// createDocumentStore({ owned: { motion } }) as the motion domain uses it: one owned slice, its revision, its history,
/// at most one open transaction. In dev (the Studio's dev server, and here by default) a write outside a bus run is
/// refused, as the JS refuses it.
pub struct DocumentStore {
	slice: Arc<TVal>,
	pub revision: u64,
	pub domain_revision: u64,
	history: History,
	/// The open transaction: its number and the slice it began from.
	active: Option<(u64, Arc<TVal>)>,
	sessions: u64,
	running: u32,
	pub dev: bool,
	ids: u64,
	/// Set by a publication; the domain projects and clears it.
	pub(crate) published: bool,
}

impl DocumentStore {
	pub fn new(owned: TVal) -> DocumentStore {
		let slice = Arc::new(owned);
		DocumentStore {
			history: History { past: Vec::new(), present: HistoryEntry { history_entry_id: None, snapshot: slice.clone() }, future: Vec::new() },
			slice,
			revision: 0,
			domain_revision: 0,
			active: None,
			sessions: 0,
			running: 0,
			dev: true,
			ids: 0,
			published: false,
		}
	}
	pub fn read(&self) -> &Arc<TVal> {
		&self.slice
	}
	fn publish(&mut self, next: Arc<TVal>) {
		if Arc::ptr_eq(&next, &self.slice) {
			return;
		}
		self.domain_revision += 1;
		self.slice = next;
		self.revision += 1;
		self.published = true;
	}
	/// A history entry id (the JS draws crypto.randomUUID; ids only name entries within a session).
	fn entry_id(&mut self) -> String {
		self.ids += 1;
		format!("00000000-0000-4000-8000-{:012x}", self.ids)
	}
	pub fn begin_action(&mut self) -> PResult<u64> {
		if self.active.is_some() {
			return fail("TARGET_BUSY", "A document transaction is already open.");
		}
		self.sessions += 1;
		self.active = Some((self.sessions, self.slice.clone()));
		Ok(self.sessions)
	}
	fn check(&self, session: u64) -> PResult<()> {
		match &self.active {
			Some((s, _)) if *s == session => Ok(()),
			_ => fail("STALE_TARGET", "Document transaction is no longer current."),
		}
	}
	/// session.run's guard: entered before the function, left after it.
	pub fn enter(&mut self, session: u64) -> PResult<()> {
		self.check(session)?;
		self.running += 1;
		Ok(())
	}
	pub fn leave(&mut self) {
		self.running = self.running.saturating_sub(1);
	}
	/// session.mark().
	pub fn mark(&self, session: u64) -> PResult<Arc<TVal>> {
		self.check(session)?;
		Ok(self.slice.clone())
	}
	/// session.rollback(mark = before).
	pub fn rollback(&mut self, session: u64, mark: Option<Arc<TVal>>) -> PResult<()> {
		self.check(session)?;
		let to = mark.unwrap_or_else(|| self.active.as_ref().unwrap().1.clone());
		self.publish(to);
		Ok(())
	}
	/// session.cancel({ restore }): false when the session is no longer the open one.
	pub fn cancel(&mut self, session: u64, restore: bool) -> bool {
		match self.active.take() {
			Some((s, before)) if s == session => {
				if restore {
					self.publish(before);
				}
				true
			}
			other => {
				self.active = other;
				false
			}
		}
	}
	/// session.commit(): the history entry's id, or None when nothing changed.
	pub fn commit(&mut self, session: u64) -> PResult<Option<String>> {
		self.check(session)?;
		let (_, before) = self.active.take().unwrap();
		if Arc::ptr_eq(&before, &self.slice) {
			return Ok(None);
		}
		let id = self.entry_id();
		let next = HistoryEntry { history_entry_id: Some(id.clone()), snapshot: self.slice.clone() };
		// pushHistory: the reference-equality short-circuit
		if !Arc::ptr_eq(&next.snapshot, &self.history.present.snapshot) {
			let present = std::mem::replace(&mut self.history.present, next);
			self.history.past.push(present);
			if self.history.past.len() > HISTORY_LIMIT {
				self.history.past.remove(0);
			}
			self.history.future.clear();
		}
		Ok(Some(id))
	}
	/// write's guard: (true) when the write must open its own transaction (recordAction).
	fn write_guard(&self) -> PResult<bool> {
		if self.dev && self.running == 0 {
			return Err(ProtocolError::new("TypeError", "A store-owned motion write requires a bus run."));
		}
		if self.active.is_none() {
			return Ok(true);
		}
		if self.running == 0 {
			return fail("TARGET_BUSY", "A document transaction owns this write.");
		}
		Ok(false)
	}
	/// undo / redo: the entry stepped over, None when there is none.
	pub fn step(&mut self, redo: bool) -> PResult<Option<HistoryEntry>> {
		if self.active.is_some() {
			return fail("TARGET_BUSY", "Finish the document transaction before traversing history.");
		}
		let h = &mut self.history;
		let entry = if redo { h.future.first().cloned() } else { Some(h.present.clone()) };
		if redo {
			if h.future.is_empty() {
				return Ok(None);
			}
			let present = h.future.remove(0);
			let old = std::mem::replace(&mut h.present, present);
			h.past.push(old);
		} else {
			if h.past.is_empty() {
				return Ok(None);
			}
			let present = h.past.pop().unwrap();
			let old = std::mem::replace(&mut h.present, present);
			h.future.insert(0, old);
		}
		let snap = self.history.present.snapshot.clone();
		self.publish(snap);
		Ok(entry)
	}
	pub fn can_undo(&self, id: Option<&str>) -> bool {
		self.active.is_none() && !self.history.past.is_empty() && (id.is_none() || self.history.present.history_entry_id.as_deref() == id)
	}
	pub fn can_redo(&self) -> bool {
		self.active.is_none() && !self.history.future.is_empty()
	}
	pub fn history(&self) -> &History {
		&self.history
	}
	pub fn depths(&self) -> (usize, usize) {
		(self.history.past.len(), self.history.future.len())
	}
	/// isRetained(id): the oldest snapshot has no pre-image.
	pub fn is_retained(&self, id: &str) -> bool {
		let h = &self.history;
		let mut retained: Vec<&HistoryEntry> = Vec::new();
		if !h.past.is_empty() {
			retained.extend(h.past.iter().skip(1));
			retained.push(&h.present);
		}
		retained.extend(h.future.iter());
		retained.iter().any(|e| e.history_entry_id.as_deref() == Some(id))
	}
	/// Test only: the slice put back to a recorded one in place (the present history entry with it), no entry made.
	#[cfg(test)]
	pub(crate) fn force_present(&mut self, slice: Arc<TVal>) {
		self.history.present.snapshot = slice.clone();
		self.publish(slice);
	}
	pub fn active_session(&self) -> Option<u64> {
		self.active.as_ref().map(|(s, _)| *s)
	}
}

// ------------------------------------------------------------------------------------------------------------------
// The motion domain (createMotionDomain)
// ------------------------------------------------------------------------------------------------------------------

/// A layer's identity: the slice it was read from and its character (None: no row, a fresh empty layer, equal to
/// nothing, as `emptyMotionLayer(id)` is a new object on every read).
#[derive(Clone, Debug)]
pub struct LayerRef(Option<(Weak<TVal>, String)>);

impl PartialEq for LayerRef {
	fn eq(&self, other: &LayerRef) -> bool {
		match (&self.0, &other.0) {
			(Some((a, i)), Some((b, j))) => i == j && Weak::ptr_eq(a, b) && a.strong_count() > 0,
			_ => false,
		}
	}
}

/// An open gesture (one drag): the rigs before it, its transaction and the action it updates.
#[derive(Clone, Debug, Default)]
pub struct Gesture {
	pub rigs: Vec<(String, TVal)>,
	pub id: Option<String>,
	pub tx: Option<u64>,
}

/// The motion domain: per character, the take descriptors and the IK edits a project saves, in a document store with
/// undo and redo; `project()` hands them to the viewport (the cast's motion, the IK states).
pub struct MotionDomain {
	pub host: Box<dyn MotionHost>,
	pub lanes: Box<dyn Lanes>,
	/// Compiled takes by resource id (structuredClone of the installed take), in insertion order.
	takes: Vec<(String, TVal)>,
	/// The rendered take of a stored descriptor: (slice, character, full) -> take.
	decoded: Vec<(Weak<TVal>, String, bool, Arc<TVal>)>,
	/// Rig pre-images of a slice (rigImages): what Undo puts the rigs back to.
	rig_images: Vec<(Weak<TVal>, Vec<(String, TVal)>)>,
	pub native: DocumentStore,
	published_ids: Vec<String>,
	view_revision: u64,
	pub gesture: Option<Gesture>,
	uuids: u64,
}

fn row_id(row: &TVal) -> &str {
	row.get("id").str()
}

/// The row of a character in a slice.
fn row_in<'a>(slice: &'a TVal, id: &str) -> Option<&'a TVal> {
	js::arr(slice).iter().find(|r| row_id(r) == id)
}

impl MotionDomain {
	/// createMotionDomain(appContext, characters).
	pub fn new(host: Box<dyn MotionHost>, lanes: Box<dyn Lanes>, characters: &TVal) -> MotionDomain {
		let mut d = MotionDomain { host, lanes, takes: Vec::new(), decoded: Vec::new(), rig_images: Vec::new(), native: DocumentStore::new(TVal::Arr(Vec::new())), published_ids: Vec::new(), view_revision: 0, gesture: None, uuids: 0 };
		let rows = d.references(characters);
		let owned = d.normalize(&rows);
		d.native = DocumentStore::new(owned);
		d
	}

	/// A take's resource id (the JS draws crypto.randomUUID: the port draws its own, PORT-pose.md "Changed").
	fn random_uuid(&mut self) -> String {
		self.uuids += 1;
		format!("7a4e0000-0000-4000-8000-{:012x}", self.uuids)
	}

	/// The saved cast rows as motion rows: each saved take source restored, the saved IK edits.
	pub fn references(&mut self, entries: &TVal) -> TVal {
		let entries = self.host.register_cast_rigs(entries);
		let mut out = Vec::new();
		for entry in js::arr(&entries) {
			let id = row_id(entry).to_string();
			let saved = self.lanes.normalize_take_source(entry.get("motionTake"));
			let take = if saved.truthy() { self.restored_take(&id, &saved) } else { TVal::Null };
			let edits = entry.get("ikEdits");
			let field = |k: &str| js::or(edits.get(k), TVal::Arr(Vec::new()));
			out.push(js::obj(vec![("id", js::s(&id)), ("take", take.clone()), ("fullTake", take), ("ikKeys", field("keys")), ("ikPins", field("pins")), ("ikPinResiduals", field("pinResiduals"))]));
		}
		TVal::Arr(out)
	}

	/// snapshotTake(take, resourceId = crypto.randomUUID(), source = null, stored = true).
	pub fn snapshot_take(&mut self, take: &TVal, resource_id: Option<String>, source: Option<TVal>, stored: bool) -> TVal {
		let resource_id = resource_id.unwrap_or_else(|| self.random_uuid());
		if !take.truthy() {
			return TVal::Null;
		}
		if take.get("resourceId").truthy() {
			return js::spread(take, &TVal::Obj(Vec::new()));
		}
		if stored {
			self.takes.retain(|(k, _)| *k != resource_id);
			self.takes.push((resource_id.clone(), take.clone()));
		}
		let source = match source {
			Some(s) if !s.is_nullish() => s,
			_ => {
				let objects = self.host.store_objects();
				self.lanes.take_source(take, &objects)
			}
		};
		let mut fields = vec![
			("resourceId", js::s(&resource_id)),
			("frames", take.get("frames").clone()),
			("fps", take.get("fps").clone()),
			("prompt", js::or(take.get("prompt"), js::s(""))),
			("studioTakeId", js::or(take.get("studioTakeId"), js::s(&resource_id))),
		];
		if source.truthy() {
			fields.push(("source", source));
		}
		if take.get("edit").truthy() {
			fields.push(("edit", take.get("edit").clone()));
		}
		if take.get("baked").truthy() {
			fields.push(("baked", take.get("baked").clone()));
		}
		js::obj(fields)
	}

	/// restoredTake(id, { takeId, edit, baked, ...source }).
	fn restored_take(&mut self, id: &str, saved: &TVal) -> TVal {
		let TVal::Obj(fields) = saved else { return TVal::Null };
		let source = TVal::Obj(fields.iter().filter(|(k, _)| !matches!(k.as_str(), "takeId" | "edit" | "baked")).cloned().collect());
		let spec = source.get("spec");
		let take_id = saved.get("takeId");
		let take = js::obj(vec![
			("schema", source.get("schema").clone()),
			("frames", js::n(js_round(spec.get("frames").num()))),
			("fps", js::n(24.0)),
			("prompt", js::or(spec.get("label"), js::s(""))),
			("studioTakeId", take_id.clone()),
			("edit", saved.get("edit").clone()),
			("baked", saved.get("baked").clone()),
		]);
		let resource = format!("restore:{id}:{}", if take_id.is_nullish() { "take-v3".to_string() } else { js_text(take_id) });
		self.snapshot_take(&take, Some(resource), Some(source), false)
	}

	/// normalize(rows): every row a full motion layer, its take descriptors owned, band keys converted.
	pub fn normalize(&mut self, rows: &TVal) -> TVal {
		self.normalize_owned(rows.clone())
	}

	/// normalize over rows the caller gives away (a write's update): fields move instead of being copied.
	fn normalize_owned(&mut self, rows: TVal) -> TVal {
		let TVal::Arr(rows) = rows else { return TVal::Arr(Vec::new()) };
		let mut out = Vec::with_capacity(rows.len());
		for row in rows {
			let TVal::Obj(fields) = row else { continue };
			let row = TVal::Obj(Vec::new());
			let id = fields.iter().find(|(k, _)| k == "id").map(|(_, v)| v.str().to_string()).unwrap_or_default();
			let field = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v).unwrap_or(&TVal::Undef);
			let take = self.snapshot_take(field("take"), None, None, true);
			let full_src = js::or(field("fullTake"), field("take").clone());
			let full = self.snapshot_take(&full_src, None, None, true);
			let take_frames = field("take").get("frames");
			let last = if take_frames.is_nullish() { f64::INFINITY } else { take_frames.num() } - 1.0;
			let keys = match field("ikKeys") {
				k if k.is_nullish() => self.lanes.convert_band_keys(&TVal::Arr(Vec::new()), last),
				k => self.lanes.convert_band_keys(k, last),
			};
			let _ = row;
			// { ...emptyMotionLayer(row.id), ...row, take, fullTake, ikKeys, ikPins, ikPinResiduals, committedIkEdits }
			let mut next = self.lanes.empty_motion_layer(&id);
			for (k, v) in fields {
				match k.as_str() {
					"take" | "fullTake" | "ikKeys" => js::set(&mut next, &k, TVal::Undef),
					"ikPins" | "ikPinResiduals" | "committedIkEdits" if v.is_nullish() => js::set(&mut next, &k, TVal::Arr(Vec::new())),
					_ => js::set(&mut next, &k, v),
				}
			}
			js::set(&mut next, "take", take);
			js::set(&mut next, "fullTake", full);
			js::set(&mut next, "ikKeys", keys);
			for k in ["ikPins", "ikPinResiduals", "committedIkEdits"] {
				if next.get(k).is_nullish() {
					js::set(&mut next, k, TVal::Arr(Vec::new()));
				}
			}
			out.push(next);
		}
		TVal::Arr(out)
	}

	/// read(): the stored rows.
	pub fn read(&self) -> Arc<TVal> {
		self.native.read().clone()
	}

	/// layer(id): the character's row, or an empty layer.
	pub fn layer(&self, id: &str) -> TVal {
		js::arr(self.native.read()).iter().find(|r| row_id(r) == id).cloned().unwrap_or_else(|| self.lanes.empty_motion_layer(id))
	}

	/// The identity of layer(id) (see [`LayerRef`]).
	pub fn layer_ref(&self, id: &str) -> LayerRef {
		let slice = self.native.read();
		LayerRef(js::arr(slice).iter().any(|r| row_id(r) == id).then(|| (Arc::downgrade(slice), id.to_string())))
	}

	/// materialize(layer(id).take or .fullTake): the take as it plays (compiled, merged fixes, the timing edit).
	fn materialize(&mut self, id: &str, full: bool) -> Option<Arc<TVal>> {
		let slice = self.read();
		let take = row_in(&slice, id).map(|r| r.get(if full { "fullTake" } else { "take" }).clone()).unwrap_or(TVal::Null);
		let resource = take.get("resourceId").str().to_string();
		if take.get("source").truthy() && !self.takes.iter().any(|(k, _)| *k == resource) {
			match self.lanes.compile_take_source(take.get("source")) {
				Ok(compiled) => {
					if compiled.truthy() {
						self.takes.push((resource.clone(), compiled));
					}
				}
				Err(e) => eprintln!("[cozyclay] could not compile the saved take {e}"),
			}
		}
		if !take.truthy() || !self.takes.iter().any(|(k, _)| *k == resource) {
			return None;
		}
		let slice = self.native.read().clone();
		self.decoded.retain(|(w, ..)| w.strong_count() > 0);
		if let Some((.., t)) = self.decoded.iter().find(|(w, i, f, _)| *f == full && i == id && std::ptr::eq(w.as_ptr(), Arc::as_ptr(&slice))) {
			return Some(t.clone());
		}
		let TVal::Obj(meta) = &take else { return None };
		let metadata = TVal::Obj(meta.iter().filter(|(k, _)| k != "resourceId").cloned().collect());
		let compiled = self.takes.iter().find(|(k, _)| *k == resource).map(|(_, t)| t.clone()).unwrap();
		let merged = self.lanes.apply_baked(&js::spread(&compiled, &metadata));
		let rendered = Arc::new(self.lanes.render_take_edit(&merged));
		self.decoded.push((Arc::downgrade(&slice), id.to_string(), full, rendered.clone()));
		Some(rendered)
	}

	pub fn motion_for(&mut self, id: &str) -> Option<Arc<TVal>> {
		self.materialize(id, false)
	}
	pub fn full_motion_for(&mut self, id: &str) -> Option<Arc<TVal>> {
		self.materialize(id, true)
	}
	pub fn visible_motion(&mut self, id: &str) -> Option<Arc<TVal>> {
		self.motion_for(id)
	}
	pub fn frame(&self) -> f64 {
		self.host.current_frame()
	}
	pub fn rig_for(&self, id: &str) -> Option<TVal> {
		self.host.rig(id)
	}
	/// Rig-only tools refuse a capsule figure by name before looking for its rig.
	fn rig_only(&self, id: &str, feature: &str) -> PResult<()> {
		let rows = self.host.cast_rows();
		let row = js::arr(&rows).iter().find(|r| row_id(r) == id).cloned().unwrap_or(TVal::Undef);
		self.host.refuse_rig_only(&row, feature)
	}
	fn rig_snapshots(&mut self) -> Vec<(String, TVal)> {
		let ids = self.host.rig_ids();
		ids.into_iter().map(|id| {
			let image = self.host.snapshot_export_rig(&id);
			(id, image)
		}).collect()
	}
	fn ik_state_mut(&mut self, id: &str) -> Option<&mut TVal> {
		self.host.ik_states().iter_mut().find(|(k, _)| k == id).map(|(_, s)| s)
	}
	fn ik_state(&mut self, id: &str) -> Option<TVal> {
		self.ik_state_mut(id).map(|s| s.clone())
	}
	fn set_ik_state(&mut self, id: &str, state: TVal) {
		let states = self.host.ik_states();
		if let Some(slot) = states.iter_mut().find(|(k, _)| k == id) {
			slot.1 = state;
		} else {
			states.push((id.to_string(), state));
		}
	}
	/// `shared.ikStateRef.current`.
	pub fn live_ik(&mut self) -> TVal {
		match self.host.live_ik_id() {
			Some(id) => self.ik_state(&id).unwrap_or(TVal::Undef),
			None => self.host.detached_live_ik().clone(),
		}
	}
	pub fn set_live_ik(&mut self, state: TVal) {
		match self.host.live_ik_id() {
			Some(id) => self.set_ik_state(&id, state),
			None => *self.host.detached_live_ik() = state,
		}
	}

	/// project(): the stored layers to the viewport: each character's take and placement to the cast, its IK state
	/// (keys, tracked parts, pins), its rig posed at the frame; then the live IK state is the loaded character's.
	pub fn project(&mut self) {
		let saved_rigs = {
			let slice = self.native.read().clone();
			self.rig_images.iter().find(|(w, _)| std::ptr::eq(w.as_ptr(), Arc::as_ptr(&slice))).map(|(_, m)| m.clone())
		};
		let mut ids: Vec<String> = self.published_ids.clone();
		for row in js::arr(&self.read()) {
			let id = row_id(row).to_string();
			if !ids.contains(&id) {
				ids.push(id);
			}
		}
		let slice = self.read();
		let empty = TVal::Obj(Vec::new());
		for id in &ids {
			let row = row_in(&slice, id).unwrap_or(&empty);
			let take = self.visible_motion(id);
			let full = self.full_motion_for(id);
			self.host.publish_motion(id, take.as_ref());
			let placement = self.lanes.placement_rows(row.get("ikKeys"));
			self.host.publish_placement(id, &placement);
			self.host.set_motion_full(id, full.as_ref());
			if self.ik_state_mut(id).is_none() {
				let fresh = self.lanes.create_ik_state();
				self.set_ik_state(id, fresh);
			}
			let keys = self.lanes.decode_motion_keys(row.get("ikKeys"));
			let mut tracked = js::tracked_of(&keys);
			if let TVal::Set(items) = &mut tracked {
				items.retain(|t| t.str() != PLACEMENT_TRACK);
			}
			let pins = self.lanes.decode_range_pins(row.get("ikPins"));
			let residuals = self.lanes.decode_range_pin_residuals(row.get("ikPinResiduals"));
			let state = self.ik_state_mut(id).unwrap();
			js::set(state, "keys", keys);
			js::set(state, "tracked", tracked);
			js::set(state, "pins", pins);
			js::set(state, "pinResiduals", residuals);
			if let Some(rig) = self.rig_for(id) {
				let resolved = self.lanes.resolve_ik_rig(&rig);
				if resolved.truthy() {
					let mut state = self.ik_state(id).unwrap();
					if let TVal::Obj(f) = &resolved {
						for (k, v) in f {
							js::set(&mut state, k, v.clone());
						}
					}
					js::set(&mut state, "rig", js::s(&self.host.rig_ref(id).unwrap_or_default()));
					self.set_ik_state(id, state);
				}
				if let Some(image) = saved_rigs.as_ref().and_then(|m| m.iter().find(|(k, _)| k == id)) {
					let image = image.1.clone();
					self.host.restore_export_rig(&image);
				} else if resolved.truthy() {
					let state = self.ik_state(id).unwrap();
					let frame = self.frame();
					crate::m::domains_motion_pose_keys::pose_rig(self, id, &rig, &resolved, &state, take.as_deref(), frame);
				}
			}
		}
		self.published_ids = js::arr(&self.read()).iter().map(|r| row_id(r).to_string()).collect();
		// A first character added to an empty stage left no layer loaded: its own layer is the one on screen.
		let id = match self.host.loaded_layer() {
			Some(id) => Some(id),
			None => {
				let active = self.host.active_char_id();
				self.host.set_loaded_layer(active.clone());
				active
			}
		};
		if let Some(id) = id {
			// A character without a motion row keeps its live IK state in the map, so its first drag bakes; a swapped-in
			// state keeps the chains App resolved for the rig on screen.
			let live = self.live_ik();
			let live_is_next = self.host.live_ik_id().as_deref() == Some(id.as_str());
			if self.ik_state(&id).is_none() {
				let fresh = self.lanes.create_ik_state();
				self.set_ik_state(&id, fresh);
			}
			let mut next = self.ik_state(&id).unwrap();
			if !live_is_next && !next.get("chains").truthy() && live.get("chains").truthy() && live.get("rig").str() == self.host.active_rig_ref().unwrap_or_default() {
				js::set(&mut next, "chains", live.get("chains").clone());
				js::set(&mut next, "fkJoints", live.get("fkJoints").clone());
				js::set(&mut next, "rig", live.get("rig").clone());
				self.set_ik_state(&id, next);
			}
			self.host.set_live_ik_id(id.clone());
			let motion = self.visible_motion(&id);
			self.host.set_buffer(motion.as_ref());
		}
		self.view_revision += 1;
	}

	/// After a publication: the subscribers (project) run.
	fn settle(&mut self) {
		if self.native.published {
			self.native.published = false;
			self.project();
		}
	}

	/// write(update): the rows normalized; an update that changes no intent keeps the stored rows.
	pub fn write(&mut self, update: impl FnOnce(&mut MotionDomain, &TVal) -> TVal) -> PResult<Arc<TVal>> {
		if self.native.write_guard()? {
			// recordAction: a write outside a transaction makes its own
			let session = self.native.begin_action()?;
			self.native.enter(session)?;
			let out = self.write(update);
			self.native.leave();
			return match out {
				Ok(v) => {
					self.native.commit(session)?;
					Ok(v)
				}
				Err(e) => {
					self.native.cancel(session, true);
					self.settle();
					Err(e)
				}
			};
		}
		let before = self.read();
		let produced = update(self, &before);
		let next = self.normalize_owned(produced);
		if !self.lanes.same_motion_intent(&before, &next) {
			self.native.publish(Arc::new(next));
			self.settle();
		}
		Ok(self.read())
	}

	/// writeLayer(id, patch).
	pub fn write_layer(&mut self, id: &str, patch: Vec<(&str, TVal)>) -> PResult<Arc<TVal>> {
		let patch = js::obj(patch);
		self.write(|d, rows| {
			let list = js::arr(rows);
			if list.iter().any(|r| row_id(r) == id) {
				TVal::Arr(list.iter().map(|r| if row_id(r) == id { js::spread(r, &patch) } else { r.clone() }).collect())
			} else {
				let mut out = list.to_vec();
				out.push(js::spread(&d.lanes.empty_motion_layer(id), &patch));
				TVal::Arr(out)
			}
		})
	}

	/// pruneTakes(): a compiled take no stored row nor history entry names is dropped.
	fn prune_takes(&mut self) {
		let mut ids: Vec<String> = Vec::new();
		let h = self.native.history();
		let mut slices: Vec<Arc<TVal>> = vec![self.read()];
		slices.extend(h.past.iter().map(|e| e.snapshot.clone()));
		slices.push(h.present.snapshot.clone());
		slices.extend(h.future.iter().map(|e| e.snapshot.clone()));
		for rows in &slices {
			for row in js::arr(rows) {
				for k in ["take", "fullTake"] {
					let r = row.get(k).get("resourceId");
					if r.truthy() {
						ids.push(r.str().to_string());
					}
				}
			}
		}
		self.takes.retain(|(k, _)| ids.contains(k));
	}

	/// beginAction(preimages): the rigs' images for Undo, then the store's transaction.
	pub fn begin_action(&mut self, preimages: Option<Vec<(String, TVal)>>) -> PResult<u64> {
		let mut images = match &self.gesture {
			Some(g) => g.rigs.clone(),
			None => self.rig_snapshots(),
		};
		for (id, image) in preimages.unwrap_or_default() {
			if let Some(slot) = images.iter_mut().find(|(k, _)| *k == id) {
				slot.1 = image;
			} else {
				images.push((id, image));
			}
		}
		let slice = self.read();
		self.set_rig_images(&slice, images);
		self.native.begin_action()
	}
	fn set_rig_images(&mut self, slice: &Arc<TVal>, images: Vec<(String, TVal)>) {
		self.rig_images.retain(|(w, _)| w.strong_count() > 0 && !std::ptr::eq(w.as_ptr(), Arc::as_ptr(slice)));
		self.rig_images.push((Arc::downgrade(slice), images));
	}
	/// session.run(fn).
	pub fn run_in<T>(&mut self, session: u64, f: impl FnOnce(&mut MotionDomain) -> PResult<T>) -> PResult<T> {
		self.native.enter(session)?;
		let out = f(self);
		self.native.leave();
		out
	}
	/// session.commit(): then the rigs' images of the new slice, and the takes pruned.
	pub fn commit_action(&mut self, session: u64) -> PResult<Option<String>> {
		let result = self.native.commit(session)?;
		let slice = self.read();
		let images = self.rig_snapshots();
		self.set_rig_images(&slice, images);
		self.prune_takes();
		Ok(result)
	}
	/// session.cancel(): the slice the transaction began from.
	pub fn cancel_action(&mut self, session: u64) -> bool {
		let out = self.native.cancel(session, true);
		self.settle();
		out
	}
	/// session.rollback(mark).
	pub fn rollback_action(&mut self, session: u64, mark: Option<Arc<TVal>>) -> PResult<()> {
		self.native.rollback(session, mark)?;
		self.settle();
		Ok(())
	}

	pub fn set_keys(&mut self, id: &str, keys: &TVal) -> PResult<()> {
		let encoded = self.lanes.encode_motion_keys(keys);
		self.write_layer(id, vec![("ikKeys", encoded)]).map(|_| ())
	}
	pub fn set_range_pin_state(&mut self, id: &str, state: &TVal) -> PResult<()> {
		let keys = self.lanes.encode_motion_keys(state.get("keys"));
		let pins = self.lanes.encode_range_pins(state.get("pins"));
		let residuals = self.lanes.encode_range_pin_residuals(state.get("pinResiduals"));
		self.write_layer(id, vec![("ikKeys", keys), ("ikPins", pins), ("ikPinResiduals", residuals)]).map(|_| ())
	}
	/// rangePinState(id): the layer's keys, pins and residuals as an IK state.
	pub fn range_pin_state(&self, id: &str) -> TVal {
		let row = self.layer(id);
		let keys = self.lanes.decode_motion_keys(row.get("ikKeys"));
		let tracked = js::tracked_of(&keys);
		js::with(&self.lanes.create_ik_state(), vec![("keys", keys), ("tracked", tracked), ("pins", self.lanes.decode_range_pins(row.get("ikPins"))), ("pinResiduals", self.lanes.decode_range_pin_residuals(row.get("ikPinResiduals")))])
	}
	/// removePin(id, pinId): the pin, its keys and its residuals go.
	pub fn remove_pin(&mut self, id: &str, pin_id: &str) -> PResult<()> {
		let mut state = self.range_pin_state(id);
		self.lanes.remove_range_pin_keys(&mut state, pin_id);
		for k in ["pins", "pinResiduals"] {
			if let TVal::Obj(f) = &mut state {
				if let Some((_, m)) = f.iter_mut().find(|(n, _)| n == k) {
					js::map_delete(m, &js::s(pin_id));
				}
			}
		}
		self.set_range_pin_state(id, &state)
	}

	/// bakeRangePin(id, spec, replaceExisting, projectionOnly): the pin's keys over its range; { residuals }.
	pub fn bake_range_pin(&mut self, id: &str, spec: &TVal, replace_existing: bool, projection_only: bool) -> PResult<TVal> {
		self.rig_only(id, "ik")?;
		let motion = self.motion_for(id);
		let rig = self.rig_for(id);
		let resolved = rig.as_ref().map(|r| self.lanes.resolve_ik_rig(r)).unwrap_or(TVal::Null);
		let (Some(motion), true) = (motion, resolved.truthy()) else {
			return fail("TARGET_NOT_READY", "Load a take and rig for this character first.");
		};
		let pin = self.lanes.normalize_range_pin(spec, motion.get("frames").num())?;
		let mut state = self.range_pin_state(id);
		let tracks = self.lanes.range_pin_tracks(&pin);
		let (start, end) = (pin.get("startFrame").num(), pin.get("endFrame").num());
		let overlap = js::map_entries(state.get("pins")).iter().any(|(_, other)| {
			other.get("id") != pin.get("id") && self.lanes.range_pin_tracks(other).iter().any(|t| tracks.contains(t)) && start.max(other.get("startFrame").num()) <= end.min(other.get("endFrame").num())
		});
		if overlap {
			return fail("INVALID_ARGUMENT", "A required track already has an overlapping pin.");
		}
		let mut at = start;
		while at <= end {
			let key = js::n(at);
			if let TVal::Obj(f) = &mut state {
				if let Some((_, keys)) = f.iter_mut().find(|(n, _)| n == "keys") {
					if let Some(entry) = js::map_get_mut(keys, &key) {
						for track in &tracks {
							let t = js::s(track);
							if let Some(k) = js::map_get(entry, &t) {
								if k.get("pin") != pin.get("id") {
									if !replace_existing {
										return fail("INVALID_ARGUMENT", "Confirm Replace existing keys before applying this pin.");
									}
									js::map_delete(entry, &t);
								}
							}
						}
						if js::map_entries(entry).is_empty() {
							js::map_delete(keys, &key);
						}
					}
				}
			}
			at += 1.0;
		}
		let saved_keys = state.get("keys").clone();
		let rig_id = id.to_string();
		let frames = motion.get("frames").num();
		let fps = motion.get("fps").num();
		let result = {
			let (host, lanes) = (&mut self.host, &self.lanes);
			let objects = host.scene_objects();
			let attach: Vec<(String, Option<M4>)> = Vec::new();
			let _ = attach;
			let host_ptr: *mut Box<dyn MotionHost> = host;
			let mut object_world_matrix = |object_id: &str, at: f64| -> Option<M4> {
				let object = js::arr(&objects).iter().find(|o| o.get("id").str() == object_id)?.clone();
				let local = lanes.range_pin_object_matrix_at(&object, at, frames, fps);
				let attach = object.get("attach");
				// SAFETY: the host is borrowed by one callback at a time (the solver calls them in turn)
				let parent = if attach.truthy() { unsafe { (*host_ptr).attach_frame(attach.get("characterId").str(), attach.get("bone").is_nullish().then_some(None).unwrap_or(Some(attach.get("bone").str()))) } } else { None };
				Some(match parent {
					Some(p) => mat_mul(&p, &local),
					None => local,
				})
			};
			let motion_v: &TVal = &motion;
			let mut apply_raw = |at: f64| unsafe { (*host_ptr).pose_member_at_frame(&rig_id, Some(motion_v), None, at, None) };
			// applyRangePin holds this pin's keys out of the state it is given, and applyLayer evaluates that same
			// state (the JS passes one object to both)
			let mut working = state.clone();
			let state_ptr: *const TVal = &working;
			let mut apply_layer = |at: f64| unsafe {
				(*host_ptr).pose_member_at_frame(&rig_id, Some(motion_v), None, at, None);
				lanes.ik_evaluate(resolved.get("chains"), &*state_ptr, at, resolved.get("fkJoints"), 6.0);
			};
			let r = lanes.apply_range_pin(&resolved, &mut working, &pin, &mut object_world_matrix, &mut apply_raw, &mut apply_layer);
			r
		};
		js::set(&mut state, "keys", saved_keys);
		let result = result?;
		self.lanes.remove_range_pin_keys(&mut state, pin.get("id").str());
		for (at, entry) in js::map_entries(result.get("entries")).to_vec() {
			if let TVal::Obj(f) = &mut state {
				let keys = &mut f.iter_mut().find(|(n, _)| n == "keys").unwrap().1;
				if js::map_get(keys, &at).is_none() {
					js::map_set(keys, at.clone(), TVal::Map(Vec::new()));
				}
				let frame_entry = js::map_get_mut(keys, &at).unwrap();
				for (track, key) in js::map_entries(&entry) {
					js::map_set(frame_entry, track.clone(), key.clone());
				}
			}
			for (track, _) in js::map_entries(&entry) {
				if let TVal::Obj(f) = &mut state {
					if let Some((_, t)) = f.iter_mut().find(|(n, _)| n == "tracked") {
						js::set_add(t, track.clone());
					}
				}
			}
		}
		let residuals = TVal::Arr(js::arr(result.get("residuals")).iter().map(|e| js::spread(e, &TVal::Obj(Vec::new()))).collect());
		if let TVal::Obj(f) = &mut state {
			if let Some((_, pins)) = f.iter_mut().find(|(n, _)| n == "pins") {
				js::map_set(pins, pin.get("id").clone(), self.lanes.clone_range_pin(&pin));
			}
			if let Some((_, res)) = f.iter_mut().find(|(n, _)| n == "pinResiduals") {
				js::map_set(res, pin.get("id").clone(), residuals.clone());
			}
		}
		// A reload refreshes only the projected bake; authored edits use the bus.
		if projection_only {
			if let Some(live) = self.ik_state_mut(id) {
				if let TVal::Obj(f) = &state {
					for (k, v) in f {
						js::set(live, k, v.clone());
					}
				}
			}
		} else {
			self.set_range_pin_state(id, &state)?;
		}
		Ok(js::obj(vec![("residuals", result.get("residuals").clone())]))
	}

	/// editKeys(id, mutate): the layer's keys as an IK state, changed by `mutate`, written back.
	pub fn edit_keys<T>(&mut self, id: &str, mutate: impl FnOnce(&mut MotionDomain, &mut TVal) -> PResult<T>) -> PResult<T> {
		let keys = self.lanes.decode_motion_keys(self.layer(id).get("ikKeys"));
		let mut state = js::with(&self.lanes.create_ik_state(), vec![("keys", keys)]);
		let tracked = js::tracked_of(state.get("keys"));
		js::set(&mut state, "tracked", tracked);
		let result = mutate(self, &mut state)?;
		self.set_keys(id, state.get("keys"))?;
		Ok(result)
	}

	/// setKey(id, frame, tracks): each named track replaces its key at the frame.
	pub fn set_key(&mut self, id: &str, at: f64, tracks: &TVal) -> PResult<()> {
		self.edit_keys(id, |d, state| {
			let decoded = d.lanes.decode_motion_keys(&TVal::Arr(vec![js::obj(vec![("frame", js::n(at)), ("tracks", tracks.clone())])]));
			let incoming = js::map_get(&decoded, &js::n(at)).cloned().unwrap_or(TVal::Map(Vec::new()));
			let keys = keys_mut(state);
			let mut entry = js::map_get(keys, &js::n(at)).cloned().unwrap_or(TVal::Map(Vec::new()));
			for (track, key) in js::map_entries(&incoming) {
				js::map_set(&mut entry, track.clone(), key.clone());
			}
			js::map_set(keys, js::n(at), entry);
			Ok(())
		})
	}

	/// moveKey(id, from, to): onto its own frame changes nothing; onto an occupied frame refuses.
	pub fn move_key(&mut self, id: &str, from: f64, to: f64) -> PResult<()> {
		if from == to {
			return Ok(());
		}
		self.edit_keys(id, |_, state| {
			let keys = keys_mut(state);
			if !js::map_has(keys, &js::n(from)) || js::map_has(keys, &js::n(to)) {
				return fail("INVALID_ARGUMENT", format!("Cannot move IK key {} to occupied frame {}.", js::num_text(from), js::num_text(to)));
			}
			let entry = js::map_get(keys, &js::n(from)).cloned().unwrap();
			js::map_delete(keys, &js::n(from));
			js::map_set(keys, js::n(to), entry);
			Ok(())
		})
	}

	fn synchronize_timeline(&mut self) {
		self.host.sync_timeline();
	}

	/// replace(id, take, { ikKeys, ikPins, ikPinResiduals }): install a take (motion.compile); one descriptor serves as
	/// the visible and the full take.
	pub fn replace(&mut self, id: &str, take: &TVal, ik_keys: TVal, ik_pins: TVal, ik_pin_residuals: TVal) -> PResult<()> {
		let descriptor = self.snapshot_take(take, None, None, true);
		self.write_layer(id, vec![("take", descriptor.clone()), ("fullTake", descriptor), ("ikKeys", ik_keys), ("ikPins", ik_pins), ("ikPinResiduals", ik_pin_residuals), ("committedIkEdits", TVal::Arr(Vec::new()))])?;
		self.synchronize_timeline();
		Ok(())
	}

	/// clear(id): the take and its IK corrections go.
	pub fn clear(&mut self, id: &str) -> PResult<()> {
		let empty = || TVal::Arr(Vec::new());
		self.write_layer(id, vec![("take", TVal::Null), ("fullTake", TVal::Null), ("ikKeys", empty()), ("ikPins", empty()), ("ikPinResiduals", empty()), ("committedIkEdits", empty())])?;
		self.synchronize_timeline();
		Ok(())
	}

	/// keyPose(id, frame, pose) (ik.applyPose): the pose on the rig over the bind positions, every part keyed.
	pub fn key_pose(&mut self, id: &str, at: f64, pose: &TVal) -> PResult<()> {
		self.rig_only(id, "pose")?;
		let rig = self.rig_for(id);
		let resolved = rig.as_ref().map(|r| self.lanes.resolve_ik_rig(r)).unwrap_or(TVal::Null);
		let Some(rig) = rig.filter(|_| resolved.truthy()) else {
			return fail("TARGET_NOT_READY", "The character rig is not loaded.");
		};
		self.lanes.restore_bind_positions(&rig);
		self.lanes.rest_fingers(resolved.get("fkJoints"));
		self.lanes.apply_pose(&rig, &js::spread(&self.host.rest_bones(), pose.get("bones")));
		let root_y = if pose.get("rootY").is_nullish() { 0.0 } else { pose.get("rootY").num() };
		self.lanes.apply_hips_offset(&rig, root_y);
		self.edit_keys(id, |d, state| {
			let mut tracked = TVal::Set(Vec::new());
			for (k, _) in js::map_entries(resolved.get("chains")).iter().chain(js::map_entries(resolved.get("fkJoints"))) {
				js::set_add(&mut tracked, k.clone());
			}
			js::set(state, "tracked", tracked);
			d.lanes.ik_bake_keyframe(resolved.get("chains"), state, at, resolved.get("fkJoints"));
			Ok(())
		})
	}

	pub fn view_revision(&self) -> u64 {
		self.view_revision
	}
	pub fn can_undo(&self, id: Option<&str>) -> bool {
		self.native.can_undo(id)
	}
	/// document(): the rows, each take with the frames and fps it plays at.
	pub fn document(&mut self) -> TVal {
		let rows = self.read();
		let mut out = Vec::new();
		for row in js::arr(&rows) {
			match self.motion_for(row_id(row)) {
				Some(take) => out.push(js::with(row, vec![("take", js::with(row.get("take"), vec![("frames", take.get("frames").clone()), ("fps", take.get("fps").clone())]))])),
				None => out.push(row.clone()),
			}
		}
		js::obj(vec![("motion", TVal::Arr(out))])
	}
	/// sceneSlice(slices): the stored motion slice, else the cast's saved rows.
	pub fn scene_slice(&mut self, slices: &TVal) -> TVal {
		if slices.get("motion").is_nullish() {
			self.references(slices.get("cast"))
		} else {
			slices.get("motion").clone()
		}
	}
	/// publish(rows) / commitDraft(rows).
	pub fn publish(&mut self, rows: &TVal) -> PResult<Arc<TVal>> {
		let rows = rows.clone();
		self.write(move |_, _| rows)
	}
	/// switchLayer(id).
	pub fn switch_layer(&mut self, id: Option<String>) {
		self.host.set_loaded_layer(id);
		self.project();
		// notify(): the page's subscribers (project among them) run again
		self.project();
	}
	pub fn snapshot_legacy(&self) -> Arc<TVal> {
		self.read()
	}
	/// snapshotTarget(id): what a physics or fix tool reads of one character.
	pub fn snapshot_target(&mut self, id: &str) -> TVal {
		let state = self.host.read_studio_state();
		let keys = self.lanes.decode_motion_keys(self.layer(id).get("ikKeys"));
		let tracked = js::tracked_of(&keys);
		let character = js::arr(state.get("characters")).iter().find(|c| row_id(c) == id).cloned().unwrap_or(TVal::Undef);
		let full = self.full_motion_for(id).map(|t| (*t).clone()).unwrap_or(TVal::Null);
		let renderer = if self.rig_for(id).is_some() { self.host.snapshot_export_rig(id) } else { TVal::Null };
		js::obj(vec![
			("character", character),
			("fullMotion", full),
			("ikState", js::with(&self.lanes.create_ik_state(), vec![("keys", keys), ("tracked", tracked)])),
			("frameCount", state.get("frameCount").clone()),
			("committedIkEdits", self.layer(id).get("committedIkEdits").clone()),
			("renderer", renderer),
		])
	}
	/// removeLayer(id).
	pub fn remove_layer(&mut self, id: &str) -> PResult<Arc<TVal>> {
		self.write(|_, rows| TVal::Arr(js::arr(rows).iter().filter(|r| row_id(r) != id).cloned().collect()))
	}
}

fn keys_mut(state: &mut TVal) -> &mut TVal {
	if let TVal::Obj(f) = state {
		if !f.iter().any(|(k, _)| k == "keys") {
			f.push(("keys".to_string(), TVal::Map(Vec::new())));
		}
		return &mut f.iter_mut().find(|(k, _)| k == "keys").unwrap().1;
	}
	unreachable!("an IK state is an object")
}

/// Math.round.
pub fn js_round(x: f64) -> f64 {
	(x + 0.5).floor()
}

/// `${value}` of a string or a number.
fn js_text(v: &TVal) -> String {
	match v {
		TVal::Str(s) => s.clone(),
		TVal::Num(x) => js::num_text(*x),
		TVal::Bool(b) => b.to_string(),
		TVal::Null => "null".to_string(),
		_ => String::new(),
	}
}

/// parent.multiply(local), column-major as three.js.
fn mat_mul(a: &M4, b: &M4) -> M4 {
	let mut out = [0.0; 16];
	for c in 0..4 {
		for r in 0..4 {
			let mut s = 0.0;
			for k in 0..4 {
				s += a[k * 4 + r] * b[c * 4 + k];
			}
			out[c * 4 + r] = s;
		}
	}
	out
}

// ------------------------------------------------------------------------------------------------------------------
// The domain, its controller and its commands together: what runs a bus action
// ------------------------------------------------------------------------------------------------------------------

/// A bus receipt as the Studio's action path answers it: { ok, code, message, output }.
#[derive(Clone, Debug, PartialEq)]
pub struct Receipt {
	pub ok: bool,
	pub code: Option<String>,
	pub message: Option<String>,
	pub output: TVal,
	/// The history entry the action made (None: it changed nothing).
	pub history_entry_id: Option<String>,
	/// A gesture's transaction.
	pub tx_id: Option<u64>,
}

impl Receipt {
	pub fn refused(e: &ProtocolError) -> Receipt {
		Receipt { ok: false, code: Some(e.code.clone()), message: Some(e.message.clone()), output: TVal::Null, history_entry_id: None, tx_id: None }
	}
	/// As the Studio's QA hook records it: { ok, code, message, output }.
	pub fn to_tval(&self) -> TVal {
		let opt = |v: &Option<String>| v.as_ref().map(|s| js::s(s)).unwrap_or(TVal::Null);
		js::obj(vec![("ok", TVal::Bool(self.ok)), ("code", opt(&self.code)), ("message", opt(&self.message)), ("output", self.output.clone())])
	}
}

/// The motion domain, the IK editing controller and the motion commands of one Studio: what the kernel's `pose`
/// method drives. `run` is the bus's path for a motion action (one transaction of the motion slice per action).
pub struct Motion {
	pub domain: MotionDomain,
	pub ctl: Controller,
	pub registry: crate::m::commands_motion::Registry,
}

impl Motion {
	/// useMotion(appContext): the domain over the cast, the controller, the motion commands registered.
	pub fn new(host: Box<dyn MotionHost>, lanes: Box<dyn Lanes>) -> Motion {
		let characters = host.characters();
		let domain = MotionDomain::new(host, lanes, &characters);
		let mut registry = crate::m::commands_motion::Registry::default();
		let host = &domain.host;
		crate::m::commands_motion::register(&mut registry, &*domain.lanes, &|id| host.studio_action_declaration(id));
		let mut m = Motion { domain, ctl: Controller::default(), registry };
		let active = m.domain.host.active_char_id();
		m.domain.switch_layer(active);
		m
	}

	/// appContext.bus.run(id, args) for a motion action: the entry's availability and handler inside one transaction
	/// of the motion slice (recordAction); a refusal leaves the slice as it was.
	pub fn bus_run(&mut self, id: &str, args: &TVal) -> Receipt {
		let Some(entry) = self.registry.get(id).cloned() else {
			return Receipt::refused(&ProtocolError::new("UNKNOWN_TOOL", format!("Unknown action {id}.")));
		};
		// the registry refuses an unavailable action with its reason (studio-actions.js: TARGET_NOT_READY)
		if let Err(e) = (entry.available)(self) {
			return Receipt::refused(&ProtocolError::new("TARGET_NOT_READY", e.message));
		}
		let before = self.domain.native.revision;
		let session = match self.domain.begin_action(None) {
			Ok(s) => s,
			Err(e) => return Receipt::refused(&e),
		};
		if let Err(e) = self.domain.native.enter(session) {
			return Receipt::refused(&e);
		}
		let result = (entry.run)(self, args);
		self.domain.native.leave();
		match result {
			Ok(out) => match self.domain.commit_action(session) {
				Ok(history_entry_id) => {
					let after = self.domain.native.revision;
					// a mutation's receipt carries its output when it completed (more than one publication)
					let completed = after > before + 1;
					let output = if completed { out.get("output").clone() } else { TVal::Null };
					Receipt { ok: true, code: None, message: None, output: if output.is_nullish() { TVal::Null } else { output }, history_entry_id, tx_id: None }
				}
				Err(e) => Receipt::refused(&e),
			},
			Err(e) => {
				self.domain.cancel_action(session);
				Receipt::refused(&e)
			}
		}
	}

	/// run(id, args): the bus's receipt, a refusal as an error.
	pub fn run(&mut self, id: &str, args: &TVal) -> PResult<Receipt> {
		let r = self.bus_run(id, args);
		if !r.ok {
			return Err(ProtocolError::new(r.code.as_deref().unwrap_or(""), r.message.clone().unwrap_or_default()));
		}
		Ok(r)
	}

	/// stepHistory(redo): the open gesture ends, then one step of the motion slice's history.
	pub fn step_history(&mut self, redo: bool) -> PResult<bool> {
		let _ = self.finish_gesture(false);
		let stepped = self.domain.native.step(redo)?;
		self.domain.settle();
		Ok(stepped.is_some())
	}

	/// finishGesture(cancel): the drag's transaction commits (pointer up) or is cancelled (Escape).
	pub fn finish_gesture(&mut self, cancel: bool) -> Option<PResult<()>> {
		let active = self.domain.gesture.take()?;
		if cancel && active.tx.is_none() {
			for (_, image) in &active.rigs {
				self.domain.host.restore_export_rig(image);
			}
		}
		let tx = active.tx?;
		Some(if cancel {
			self.domain.cancel_action(tx);
			Ok(())
		} else {
			self.domain.commit_action(tx).map(|_| ())
		})
	}

	/// beginGesture(): a pointer went down; the rigs as they were.
	pub fn begin_gesture(&mut self) {
		if self.domain.gesture.is_some() {
			return;
		}
		let rigs = self.domain.rig_snapshots();
		self.domain.gesture = Some(Gesture { rigs, id: None, tx: None });
	}

	/// edit(id, args): outside a gesture a plain action; inside one, the gesture's transaction (run.begin opens it on the
	/// first edit; each edit is a run.update: the action runs again inside the same open transaction, as the bus does).
	pub fn edit(&mut self, id: &str, args: &TVal) -> PResult<Receipt> {
		if self.domain.gesture.is_none() {
			return self.run(id, args);
		}
		if let Some(g) = &self.domain.gesture {
			if g.id.as_deref().is_some_and(|g| g != id) {
				let _ = self.finish_gesture(false);
				self.begin_gesture();
			}
		}
		let entry = self.registry.get(id).cloned().ok_or_else(|| ProtocolError::new("UNKNOWN_TOOL", format!("Unknown action {id}.")))?;
		if self.domain.gesture.as_ref().unwrap().tx.is_none() {
			let session = self.domain.begin_action(None)?;
			let g = self.domain.gesture.as_mut().unwrap();
			g.id = Some(id.to_string());
			g.tx = Some(session);
		}
		let tx = self.domain.gesture.as_ref().unwrap().tx.unwrap();
		self.domain.native.enter(tx)?;
		let result = (entry.run)(self, args);
		self.domain.native.leave();
		match result {
			Ok(_) => Ok(Receipt { ok: true, code: None, message: None, output: TVal::Null, history_entry_id: None, tx_id: Some(tx) }),
			Err(e) => {
				self.domain.gesture = None;
				self.domain.cancel_action(tx);
				Err(e)
			}
		}
	}

	/// bakeCurrentKey(id, at, dragIds, preimage): bakeKey, with the rig before the drag as Undo's image.
	pub fn bake_current_key(&mut self, id: &str, at: f64, drag_ids: Option<&TVal>, preimage: Option<TVal>) -> PResult<Option<Receipt>> {
		let before = self.domain.read();
		let receipt = self.bake_key(id, at, drag_ids)?;
		if receipt.as_ref().is_some_and(|r| r.ok) && !Arc::ptr_eq(&before, &self.domain.read()) {
			if let Some(image) = preimage {
				if let Some((_, images)) = self.domain.rig_images.iter_mut().find(|(w, _)| std::ptr::eq(w.as_ptr(), Arc::as_ptr(&before))) {
					match images.iter_mut().find(|(k, _)| k == id) {
						Some(slot) => slot.1 = image,
						None => images.push((id.to_string(), image)),
					}
				}
			}
		}
		Ok(receipt)
	}

	/// bakeKey(id, at, dragIds): the dragged tracks (or every tracked part) at the frame, as ik.setKey.
	pub fn bake_key(&mut self, id: &str, at: f64, drag_ids: Option<&TVal>) -> PResult<Option<Receipt>> {
		let d = &mut self.domain;
		let Some(rig) = d.rig_for(id) else { return Ok(None) };
		let resolved = d.lanes.resolve_ik_rig(&rig);
		if !resolved.truthy() {
			return Ok(None);
		}
		let take = d.motion_for(id);
		if let Some(ids) = drag_ids {
			let keyed = {
				let (host, lanes) = (&mut d.host, &d.lanes);
				match &take {
					Some(t) => {
						let mut raw = |_rig: &TVal, _at: f64| host.play_take_frame(id, t, at); // the JS keys the drag frame, not the callback's
						lanes.bake_ik_drag_key(resolved.get("chains"), resolved.get("fkJoints"), at, ids, Some(&mut raw))
					}
					None => lanes.bake_ik_drag_key(resolved.get("chains"), resolved.get("fkJoints"), at, ids, None),
				}
			};
			if !keyed.truthy() {
				return Ok(None);
			}
			let mut keyed = keyed;
			if take.is_some() {
				if let TVal::Map(e) = &mut keyed {
					for (_, key) in e.iter_mut() {
						js::set(key, "blend", js::n(6.0));
					}
				}
			}
			let tracks = d.lanes.ik_key_json(&keyed);
			return self.run("ik.setKey", &js::obj(vec![("characterId", js::s(id)), ("frame", js::n(at)), ("tracks", tracks)])).map(Some);
		}
		// The loaded character's tracks are on the live slot, as in ikStateFor.
		let from = if Some(id.to_string()) == d.host.loaded_layer() { d.live_ik() } else { d.ik_state(id).unwrap_or(TVal::Undef) };
		let tracked = match from.get("tracked") {
			TVal::Set(items) => TVal::Set(items.clone()),
			_ => TVal::Set(Vec::new()),
		};
		let mut scratch = js::with(&d.lanes.create_ik_state(), vec![("tracked", tracked)]);
		d.lanes.ik_bake_keyframe(resolved.get("chains"), &mut scratch, at, resolved.get("fkJoints"));
		let encoded = d.lanes.encode_motion_keys(scratch.get("keys"));
		let keyed = encoded.at(0).clone();
		if !keyed.truthy() {
			return Ok(None);
		}
		self.run("ik.setKey", &js::obj(vec![("characterId", js::s(id)), ("frame", js::n(at)), ("tracks", keyed.get("tracks").clone())])).map(Some)
	}

	/// load(rows): a new store over the rows (a scene switch or an opened project).
	pub fn load(&mut self, rows: &TVal) {
		let _ = self.finish_gesture(true);
		let owned = self.domain.normalize(rows);
		self.domain.native = DocumentStore::new(owned);
		self.domain.prune_takes();
		self.domain.project();
	}

	/// dispose().
	pub fn dispose(&mut self) {
		let _ = self.finish_gesture(true);
		self.domain.takes.clear();
	}
}

// ------------------------------------------------------------------------------------------------------------------
// The IK editing controller (useMotion without React)
// ------------------------------------------------------------------------------------------------------------------

/// How far (in frames) a correction eases back to the motion under it outside its keyed range.
pub const IK_CORRECTION_BLEND_FRAMES: f64 = 6.0;

/// The rig and IK state before a drag (ikPreDragRef), and with a candidate, the pending whole-range edit.
#[derive(Clone, Debug)]
pub struct PreDrag {
	pub character_id: String,
	pub before_frame: f64,
	pub source_layer: LayerRef,
	pub rig: Option<String>,
	pub motion: Option<Arc<TVal>>,
	pub before_rig: TVal,
	pub before_keys: TVal,
	pub before_tracked: TVal,
	pub before_targets: TVal,
	pub before_plants: TVal,
	/// Set on a pending edit (drag end over a take with Fix mode off).
	pub frame: f64,
	pub start_frame: f64,
	pub end_frame: f64,
	pub ids: Vec<TVal>,
	pub candidate_keys: Option<TVal>,
}

/// useMotion's state: Pose mode, the focused handle, the drag records, the pending edit, the toggles.
#[derive(Clone, Debug)]
pub struct Controller {
	pub ik_mode: bool,
	/// ikDragRef: { frame, ids, characterId } (characterId None: an inert record after a switch mid-drag).
	pub ik_drag: Option<TVal>,
	pub ik_pre_drag: Option<PreDrag>,
	pub pending_ik_edit: Option<PreDrag>,
	pub ik_camera_memory: Vec<(String, TVal)>,
	pub ik_chains: TVal,
	pub ik_fk_joints: TVal,
	pub ik_focus: TVal,
	pub foot_snap: bool,
	pub body_contact: bool,
	/// The viewer's preference (localStorage cozyclay.pose-auto-key in the page).
	pub auto_key: bool,
	pub ik_tick: u64,
	/// "ik" (handles) or "pin" (range pins).
	pub ik_edit_tool: String,
	pub range_pin_selection: Option<String>,
	pub range_pin_part_pick: TVal,
	pub range_pin_preview: TVal,
	pub range_pin_rebuild: Option<String>,
}

impl Default for Controller {
	fn default() -> Controller {
		Controller {
			ik_mode: false,
			ik_drag: None,
			ik_pre_drag: None,
			pending_ik_edit: None,
			ik_camera_memory: Vec::new(),
			ik_chains: TVal::Null,
			ik_fk_joints: TVal::Null,
			ik_focus: TVal::Null,
			foot_snap: true,
			body_contact: true,
			auto_key: false,
			ik_tick: 0,
			ik_edit_tool: "ik".to_string(),
			range_pin_selection: None,
			range_pin_part_pick: TVal::Null,
			range_pin_preview: TVal::Null,
			range_pin_rebuild: None,
		}
	}
}

/// A drag's payload for ikSolve: a target point, a trackball swing or a hips translate (pose-gizmo.js), or Auto Pose's
/// writer.
pub enum DragTarget<'a> {
	Point(V3),
	Swing { axis: V3, angle: f64, start_quat: Q, start_parent_quat: Q },
	Translate { world_delta: V3, start_local_pos: V3 },
	/// The finger handles' target ({ point } or the like, as fingers.js reads it).
	Finger(TVal),
	/// Auto Pose: sets its bones and touches its tracks through `touch`.
	Poser(&'a mut dyn FnMut(&mut dyn FnMut(&str))),
}

impl Motion {
	fn active_id(&self) -> String {
		self.domain.host.active_char_id().unwrap_or_default()
	}
	fn ko(&self, en: &str, ko: &str, zh: Option<&str>) -> String {
		self.domain.host.ko(en, ko, zh)
	}
	fn tick(&mut self) {
		self.ctl.ik_tick += 1;
	}
	/// The active character's visible take (useMotion's `motion`).
	pub fn motion(&mut self) -> Option<Arc<TVal>> {
		let id = self.active_id();
		self.domain.visible_motion(&id)
	}
	/// committedIkEdits of the active character, and its setter.
	pub fn committed_ik_edits(&self) -> TVal {
		self.domain.layer(&self.active_id()).get("committedIkEdits").clone()
	}
	pub fn set_committed_ik_edits(&mut self, value: TVal) -> PResult<()> {
		let id = self.active_id();
		self.domain.write_layer(&id, vec![("committedIkEdits", value)]).map(|_| ())
	}
	/// The active character's pins and residuals (the Pin panel's lists).
	pub fn range_pins(&self) -> TVal {
		self.domain.lanes.encode_range_pins(self.domain.layer(&self.active_id()).get("ikPins"))
	}
	pub fn range_pin_residuals(&self) -> TVal {
		self.domain.lanes.decode_range_pin_residuals(self.domain.layer(&self.active_id()).get("ikPinResiduals"))
	}

	pub fn focus_ik_handle(&mut self, focus: TVal) {
		self.ctl.ik_focus = focus.clone();
		self.domain.host.select_ik_focus(&focus);
	}

	/// An IK correction applies across the whole installed take.
	fn selected_ik_range(&mut self) -> (f64, f64) {
		let frames = self.motion().map(|m| m.get("frames").num()).or(self.domain.host.tl_frame_count()).unwrap_or(1.0);
		let count = 1f64.max(frames);
		(0.0, count - 1.0)
	}

	fn restore_pending_ik_state(&mut self, pending: &PreDrag) -> bool {
		// A replaced take or another authored edit owns the newer state.
		if self.domain.layer_ref(&pending.character_id) != pending.source_layer {
			return false;
		}
		let keys = self.domain.lanes.copy_physics_keys(&pending.before_keys);
		let mut state = self.domain.live_ik();
		js::set(&mut state, "keys", keys);
		js::set(&mut state, "tracked", pending.before_tracked.clone());
		js::set(&mut state, "targets", pending.before_targets.clone());
		js::set(&mut state, "plants", pending.before_plants.clone());
		self.domain.set_live_ik(state.clone());
		if let Some(rig) = &pending.rig {
			let frame = self.domain.host.tl_frame();
			if pending.before_frame == frame {
				self.domain.host.restore_export_rig(&pending.before_rig);
			} else {
				self.domain.host.pose_member_at_frame(rig, pending.motion.as_deref(), Some(&state), frame, Some(IK_CORRECTION_BLEND_FRAMES));
			}
			if state.get("chains").truthy() {
				self.domain.lanes.ik_seed_targets(&state.get("chains").clone(), &mut state);
				self.domain.set_live_ik(state);
			}
		}
		true
	}

	/// cancelPendingIkEdit(): true when the preview was backed out.
	pub fn cancel_pending_ik_edit(&mut self) -> bool {
		let Some(pending) = self.ctl.pending_ik_edit.clone() else { return false };
		let restored = self.restore_pending_ik_state(&pending);
		self.ctl.pending_ik_edit = None;
		self.ctl.ik_drag = None;
		self.ctl.ik_pre_drag = None;
		self.tick();
		restored
	}

	/// applyPendingIkEdit() (Apply range, leaving Pose mode, a selection switch): the candidate keys in one action.
	pub fn apply_pending_ik_edit(&mut self) -> PResult<bool> {
		let Some(pending) = self.ctl.pending_ik_edit.clone() else { return Ok(false) };
		if self.domain.layer_ref(&pending.character_id) != pending.source_layer {
			self.cancel_pending_ik_edit();
			return Ok(false);
		}
		let session = self.domain.begin_action(Some(vec![(pending.character_id.clone(), pending.before_rig.clone())]))?;
		let keys = pending.candidate_keys.clone().unwrap_or(TVal::Map(Vec::new()));
		let id = pending.character_id.clone();
		let out = self.domain.run_in(session, |d| d.set_keys(&id, &keys));
		match out.and_then(|_| self.domain.commit_action(session)) {
			Ok(_) => {}
			Err(e) => {
				self.domain.cancel_action(session);
				return Err(e);
			}
		}
		self.ctl.pending_ik_edit = None;
		self.ctl.ik_drag = None;
		self.ctl.ik_pre_drag = None;
		if let Some(rig) = &pending.rig {
			let frame = self.domain.host.tl_frame();
			let live = self.domain.live_ik();
			self.domain.host.pose_member_at_frame(rig, pending.motion.as_deref(), Some(&live), frame, Some(IK_CORRECTION_BLEND_FRAMES));
		}
		self.tick();
		// Applied on a selection switch: name the character (its Outliner label) the edit landed on.
		let owner = if pending.character_id != self.active_id() {
			let chars = self.domain.host.characters();
			js::arr(&chars).iter().position(|c| row_id(c) == pending.character_id).map(|i| i + 1).unwrap_or(0)
		} else {
			0
		};
		let text = if owner > 0 {
			self.ko(&format!("Applied Character {owner}'s IK edit"), &format!("인물 {owner}의 IK 보정을 적용했어요"), Some(&format!("已应用角色 {owner} 的 IK 修正")))
		} else {
			let (s, e) = (js::num_text(pending.start_frame), js::num_text(pending.end_frame));
			self.ko(&format!("Applied IK correction across frames {s}–{e}"), &format!("IK 보정을 {s}–{e}프레임에 적용했어요"), Some(&format!("已在第 {s}–{e} 帧应用 IK 修正")))
		};
		self.domain.host.notify(&text);
		Ok(true)
	}

	/// The world matrix of a scene object at a frame (with its attach frame).
	fn range_pin_object_world_matrix(&mut self, object_id: &str, frame: f64) -> Option<M4> {
		let objects = self.domain.host.scene_objects();
		let object = js::arr(&objects).iter().find(|o| o.get("id").str() == object_id)?.clone();
		let motion = self.motion();
		let frame_count = motion.as_ref().map(|m| m.get("frames").num()).or(self.domain.host.tl_frame_count()).unwrap_or(f64::NAN);
		let fps = motion.as_ref().map(|m| m.get("fps").num()).unwrap_or(self.domain.host.tl_fps());
		let local = self.domain.lanes.range_pin_object_matrix_at(&object, frame, frame_count, fps);
		let attach = object.get("attach");
		if !attach.truthy() {
			return Some(local);
		}
		let bone = if attach.get("bone").is_nullish() { None } else { Some(attach.get("bone").str()) };
		match self.domain.host.attach_frame(attach.get("characterId").str(), bone) {
			Some(parent) => Some(mat_mul(&parent, &local)),
			None => Some(local),
		}
	}

	/// The rig at a frame: the take, then the live IK layer.
	fn range_pin_apply_frame(&mut self, frame: f64) {
		let motion = self.motion();
		let active = self.active_id();
		self.domain.host.pose_member_at_frame(&active, motion.as_deref(), None, frame, None);
		let state = self.domain.live_ik();
		if self.ctl.ik_chains.truthy() && !js::map_entries(state.get("keys")).is_empty() {
			self.domain.lanes.ik_evaluate(&self.ctl.ik_chains, &state, frame, &self.ctl.ik_fk_joints, IK_CORRECTION_BLEND_FRAMES);
		}
	}

	/// The draft's pin with its captured target, and where that target is at the playhead.
	fn capture_range_pin_target_for_draft(&mut self, draft: &TVal) -> PResult<Option<(TVal, V3)>> {
		let Some(motion) = self.motion() else { return Ok(None) };
		if self.domain.host.active_rig_ref().is_none() || !self.ctl.ik_chains.truthy() {
			return Ok(None);
		}
		let object = draft.get("targetKind").str() == "object";
		let chains = self.ctl.ik_chains.clone();
		let me: *mut Motion = self;
		// SAFETY: the solver calls the frame and matrix callbacks in turn, never at once
		let mut apply_frame = |f: f64| unsafe { (*me).range_pin_apply_frame(f) };
		let mut matrix = |id: &str, f: f64| unsafe { (*me).range_pin_object_world_matrix(id, f) };
		let target = self.domain.lanes.capture_range_pin_target(&chains, draft.get("track").str(), draft.get("startFrame").num(), &mut apply_frame, if object { "object" } else { "world" }, object.then(|| draft.get("objectId").str()), if object { Some(&mut matrix) } else { None })?;
		let spec = js::obj(vec![
			("id", draft.get("id").clone()),
			("track", draft.get("track").clone()),
			("startFrame", draft.get("startFrame").clone()),
			("endFrame", draft.get("endFrame").clone()),
			("blend", draft.get("blend").clone()),
			("reach", js::or(draft.get("reach"), js::s("body"))),
			("target", target),
		]);
		let pin = self.domain.lanes.normalize_range_pin(&spec, motion.get("frames").num())?;
		let frame = self.domain.host.tl_frame();
		let mut matrix2 = |id: &str, f: f64| unsafe { (*me).range_pin_object_world_matrix(id, f) };
		let world = self.domain.lanes.range_pin_target_world(&pin, frame, if object { Some(&mut matrix2) } else { None });
		Ok(Some((pin, world)))
	}

	/// previewRangePinDraft(draft): the Pin panel's preview (conflicts, overlap, target).
	pub fn preview_range_pin_draft(&mut self, draft: &TVal) {
		let mut state = self.domain.live_ik();
		self.domain.lanes.ensure_range_pin_state(&mut state);
		self.domain.set_live_ik(state.clone());
		let conflict_frames = self.domain.lanes.range_pin_conflict_frames(draft, &state);
		let overlapping = self.domain.lanes.overlapping_range_pin(draft, &state);
		let target = match self.capture_range_pin_target_for_draft(draft) {
			Ok(Some((_, w))) => TVal::Arr(w.iter().map(|x| js::n(*x)).collect()),
			_ => TVal::Null,
		};
		let next = js::obj(vec![("draft", draft.clone()), ("track", draft.get("track").clone()), ("target", target), ("conflictFrames", conflict_frames), ("overlapError", js::s(&self.domain.lanes.range_pin_overlap_message(&overlapping)))]);
		// an unchanged preview is not set again (#1195)
		if !self.domain.lanes.same_range_pin_preview(&self.ctl.range_pin_preview, &next) {
			self.ctl.range_pin_preview = next;
		}
	}

	/// applyRangePinDraft(draft): the Pin panel's Apply.
	pub fn apply_range_pin_draft(&mut self, draft: &TVal) {
		if self.motion().is_none() || self.domain.host.active_rig_ref().is_none() || !self.ctl.ik_chains.truthy() {
			return;
		}
		let mut state = self.domain.live_ik();
		self.domain.lanes.ensure_range_pin_state(&mut state);
		self.domain.set_live_ik(state.clone());
		let overlap = self.domain.lanes.overlapping_range_pin(draft, &state);
		if overlap.truthy() {
			let text = self.domain.lanes.range_pin_overlap_message(&overlap);
			self.domain.host.notify(&text);
			return;
		}
		let conflicts = self.domain.lanes.range_pin_conflict_frames(draft, &state);
		if !js::arr(&conflicts).is_empty() && !draft.get("replaceExisting").truthy() {
			let text = self.ko("Confirm Replace existing keys before applying this pin.", "이 고정을 적용하려면 기존 키 교체를 확인하세요.", None);
			self.domain.host.notify(&text);
			return;
		}
		let applied = (|| -> PResult<(TVal, V3)> {
			let (pin, world) = self.capture_range_pin_target_for_draft(draft)?.ok_or_else(|| ProtocolError::new("TypeError", "Cannot read properties of null (reading 'pin')"))?;
			let id = self.active_id();
			self.run("motion.rangePin.apply", &js::obj(vec![("characterId", js::s(&id)), ("pin", pin.clone()), ("replaceExisting", TVal::Bool(draft.get("replaceExisting").truthy()))]))?;
			Ok((pin, world))
		})();
		match applied {
			Ok((pin, world)) => {
				self.ctl.range_pin_selection = Some(pin.get("id").str().to_string());
				self.ctl.range_pin_preview = js::obj(vec![
					("draft", js::with(draft, vec![("id", pin.get("id").clone())])),
					("track", pin.get("track").clone()),
					("target", TVal::Arr(world.iter().map(|x| js::n(*x)).collect())),
					("conflictFrames", TVal::Arr(Vec::new())),
					("overlapError", js::s("")),
				]);
				self.domain.host.set_tl_playing(false);
				let (t, s, e) = (pin.get("track").str().to_string(), js_text(pin.get("startFrame")), js_text(pin.get("endFrame")));
				let text = self.ko(&format!("Applied {t} pin · frames {s}–{e}"), &format!("{t} 고정을 적용했어요 · {s}–{e}프레임"), Some(&format!("已应用 {t} 固定 · 第 {s}–{e} 帧")));
				self.domain.host.notify(&text);
			}
			Err(e) => {
				let m = e.message;
				let text = self.ko(&format!("Could not apply pin — {m}"), &format!("고정을 적용하지 못했어요 — {m}"), Some(&format!("无法应用固定 — {m}")));
				self.domain.host.notify(&text);
			}
		}
	}

	/// deleteRangePin(pinId): the Pin panel's delete.
	pub fn delete_range_pin(&mut self, pin_id: &str) -> PResult<()> {
		let mut state = self.domain.live_ik();
		self.domain.lanes.ensure_range_pin_state(&mut state);
		let Some(pin) = js::map_get(state.get("pins"), &js::s(pin_id)).cloned() else { return Ok(()) };
		let id = self.active_id();
		self.run("motion.rangePin.remove", &js::obj(vec![("characterId", js::s(&id)), ("pinId", js::s(pin_id))]))?;
		// The command updated the document; the live evaluator is cleared now too, so a draft preview made meanwhile
		// cannot report the deleted pin as overlapping.
		let mut live = self.domain.live_ik();
		self.domain.lanes.ensure_range_pin_state(&mut live);
		self.domain.lanes.remove_range_pin_keys(&mut live, pin_id);
		for k in ["pins", "pinResiduals"] {
			if let TVal::Obj(f) = &mut live {
				if let Some((_, m)) = f.iter_mut().find(|(n, _)| n == k) {
					js::map_delete(m, &js::s(pin_id));
				}
			}
		}
		let tracked = js::tracked_of(live.get("keys"));
		js::set(&mut live, "tracked", tracked);
		self.domain.set_live_ik(live);
		self.ctl.range_pin_selection = None;
		self.ctl.range_pin_preview = TVal::Null;
		self.tick();
		let t = pin.get("track").str().to_string();
		let text = self.ko(&format!("Deleted {t} pin"), &format!("{t} 고정을 삭제했어요"), Some(&format!("已删除 {t} 固定")));
		self.domain.host.notify(&text);
		Ok(())
	}

	/// snapshotIkKeys(state): a deep copy of the keys.
	pub fn snapshot_ik_keys(&self, state: &TVal) -> TVal {
		let keys = if state.get("keys").is_nullish() { TVal::Map(Vec::new()) } else { state.get("keys").clone() };
		self.domain.lanes.copy_physics_keys(&keys)
	}

	/// ikStateFor(characterId): the loaded layer's keys live on the live state, every other character's on its stored
	/// one (made on its first key).
	fn ik_state_for(&mut self, character_id: &str) -> TVal {
		if Some(character_id.to_string()) == self.domain.host.loaded_layer() {
			return self.domain.live_ik();
		}
		match self.domain.ik_state(character_id) {
			Some(s) => s,
			None => {
				let s = self.domain.lanes.create_ik_state();
				self.domain.set_ik_state(character_id, s.clone());
				s
			}
		}
	}

	/// setCharacterIkKey(characterId, frame, tracks) (character.setIkKey).
	pub fn set_character_ik_key(&mut self, character_id: &str, frame: f64, tracks: &TVal) -> PResult<()> {
		let member = self.domain.host.cast_member_of(character_id)?;
		self.domain.host.refuse_rig_only(&member, "ik")?;
		self.domain.set_key(character_id, frame, tracks)
	}

	/// removeCharacterIkKey(characterId, frame) (character.removeIkKey).
	pub fn remove_character_ik_key(&mut self, character_id: &str, frame: f64) -> PResult<()> {
		let character = self.domain.host.cast_member_of(character_id)?;
		let state = self.ik_state_for(character_id);
		if !js::map_has(state.get("keys"), &js::n(frame)) {
			let keyed = self.domain.lanes.ik_keyframes(&state);
			let list = keyed.iter().map(|f| js::num_text(*f)).collect::<Vec<_>>().join(", ");
			let name = self.domain.host.character_name(&character);
			return fail("STALE_TARGET", format!("{name} has no IK key at frame {}{}.", js::num_text(frame), if keyed.is_empty() { String::new() } else { format!("; keyed frames: {list}") }));
		}
		self.domain.edit_keys(character_id, |d, target| {
			d.lanes.ik_remove_keyframe(target, frame);
			Ok(())
		})
	}

	/// clearCharacterIkKeys(characterId) (character.clearIkKeys): how many keys went.
	pub fn clear_character_ik_keys(&mut self, character_id: &str) -> PResult<f64> {
		self.domain.host.cast_member_of(character_id)?;
		let count = js::map_entries(self.ik_state_for(character_id).get("keys")).len();
		if count == 0 {
			return Ok(0.0);
		}
		self.domain.edit_keys(character_id, |_, target| {
			for k in ["keys", "plants", "pins", "pinResiduals"] {
				if let TVal::Obj(f) = target {
					if let Some((_, m)) = f.iter_mut().find(|(n, _)| n == k) {
						if let TVal::Map(e) = m {
							e.clear();
						}
					}
				}
			}
			js::set(target, "tracked", TVal::Set(Vec::new()));
			Ok(())
		})?;
		Ok(count as f64)
	}

	/// The selection effect: switching away mid-drag makes the drag inert; a still-current preview is applied when
	/// another character is selected, dropped otherwise.
	pub fn on_selection_changed(&mut self) -> PResult<()> {
		let active = self.active_id();
		if self.ctl.ik_drag.as_ref().is_some_and(|d| d.get("characterId").str() != active) {
			self.abort_ik_drag(true);
		}
		let Some(pending) = self.ctl.pending_ik_edit.clone() else { return Ok(()) };
		let id = pending.character_id.clone();
		let other = id != active;
		let visible = self.domain.visible_motion(&id);
		let current = pending.rig == self.domain.host.rig_ref(&id) && same_take(&pending.motion, &visible) && pending.source_layer == self.domain.layer_ref(&id) && self.ctl.ik_mode && self.ctl.ik_edit_tool != "pin";
		let motion = self.motion();
		if current && other {
			self.apply_pending_ik_edit()?;
		} else if !current || other || pending.rig != self.domain.host.active_rig_ref() || !same_take(&pending.motion, &motion) {
			self.cancel_pending_ik_edit();
		}
		Ok(())
	}

	/// The object-bound pins' rebuild (an effect 150 ms after the take or the character changed): pins on a removed
	/// object lose their keys, the others bake again into the projection only (no undo entry).
	pub fn rebuild_object_pins(&mut self) {
		let stamp = format!("{}|{}", js::stringify(self.domain.layer(&self.active_id()).get("take")), self.active_id());
		if self.motion().is_none() || !self.ctl.ik_chains.truthy() || self.ctl.range_pin_rebuild.as_deref() == Some(stamp.as_str()) {
			return;
		}
		self.ctl.range_pin_rebuild = Some(stamp);
		let mut state = self.domain.live_ik();
		self.domain.lanes.ensure_range_pin_state(&mut state);
		self.domain.set_live_ik(state.clone());
		let objects = self.domain.host.scene_objects();
		let pins: Vec<TVal> = js::map_entries(state.get("pins")).iter().map(|(_, p)| p.clone()).filter(|p| p.get("target").get("space").str() == "object").collect();
		for pin in pins {
			let gone = !js::arr(&objects).iter().any(|o| o.get("id") == pin.get("target").get("objectId"));
			if gone {
				let mut live = self.domain.live_ik();
				self.domain.lanes.remove_range_pin_keys(&mut live, pin.get("id").str());
				if let TVal::Obj(f) = &mut live {
					if let Some((_, m)) = f.iter_mut().find(|(n, _)| n == "pinResiduals") {
						js::map_set(m, pin.get("id").clone(), TVal::Arr(Vec::new()));
					}
				}
				self.domain.set_live_ik(live);
			} else {
				// a prop can be unavailable while its transform remounts
				let id = self.active_id();
				let _ = self.domain.bake_range_pin(&id, &pin, false, true);
			}
		}
	}

	pub fn advance_frame(&mut self, steps: f64) {
		self.domain.host.advance_playback(steps);
	}
	pub fn step_frame(&mut self, delta: f64) {
		let f = self.domain.host.tl_frame();
		let count = self.domain.host.frame_count();
		self.domain.host.set_tl_frame(0f64.max((f + delta).min(count - 1.0)));
	}

	/// leaveIkMode(): the preview dropped, the poser camera remembered for this character.
	pub fn leave_ik_mode(&mut self) {
		self.cancel_pending_ik_edit();
		let poser = self.domain.host.camera("poser");
		if let (true, true, Some(id)) = (self.ctl.ik_mode, poser.truthy(), self.domain.host.active_char_id()) {
			self.ctl.ik_camera_memory.retain(|(k, _)| *k != id);
			self.ctl.ik_camera_memory.push((id, poser));
		}
		self.ctl.ik_mode = false;
		self.ctl.ik_focus = TVal::Null;
	}

	/// clearMotion(): the active character's take and IK corrections go (one undo brings both back).
	pub fn clear_motion_native(&mut self) -> PResult<()> {
		let id = self.active_id();
		self.domain.clear(&id)
	}
	/// clearMotion through the bus (motion.clear).
	pub fn clear_motion(&mut self) -> Receipt {
		let id = self.active_id();
		self.bus_run("motion.clear", &js::obj(vec![("characterId", js::s(&id))]))
	}

	/// Everyone but the active character, posed at a frame from their own session clips and stored corrections.
	pub fn pose_other_cast_members(&mut self, frame: f64) {
		let active = self.active_id();
		let chars = self.domain.host.characters();
		for entry in js::arr(&chars) {
			if row_id(entry) == active || self.domain.host.is_proxy_figure(entry) {
				continue;
			}
			let id = row_id(entry).to_string();
			let state = self.domain.ik_state(&id);
			let motion = entry.get("sessionMotion");
			self.domain.host.pose_member_at_frame(&id, (!motion.is_nullish()).then_some(motion), state.as_ref(), frame, Some(IK_CORRECTION_BLEND_FRAMES));
		}
	}

	/// toggleIkMode(): entering opens the handles on the current pose and the poser camera on the view; leaving applies
	/// a correction still in preview.
	pub fn toggle_ik_mode(&mut self) -> PResult<()> {
		let next = !self.ctl.ik_mode;
		if next {
			self.ctl.ik_edit_tool = "ik".to_string();
			self.domain.host.set_tl_playing(false);
			let mut live = self.domain.live_ik();
			if !live.get("tracked").truthy() {
				live = self.domain.lanes.create_ik_state();
			}
			js::set(&mut live, "chains", self.ctl.ik_chains.clone());
			js::set(&mut live, "fkJoints", self.ctl.ik_fk_joints.clone());
			js::set(&mut live, "rig", self.domain.host.active_rig_ref().map(|r| js::s(&r)).unwrap_or(TVal::Null));
			if self.ctl.ik_chains.truthy() {
				let chains = self.ctl.ik_chains.clone();
				self.domain.lanes.ik_seed_targets(&chains, &mut live);
			}
			self.domain.set_live_ik(live);
			let id = self.active_id();
			let remembered = self.ctl.ik_camera_memory.iter().find(|(k, _)| *k == id).map(|(_, p)| p.clone()).unwrap_or(TVal::Null);
			let host = &self.domain.host;
			let pose = self.domain.lanes.choose_ik_entry_pose(&js::obj(vec![
				("rememberedPose", remembered),
				("editorPose", host.camera("editor")),
				("shotPose", host.camera("shot")),
				("lookThroughShot", TVal::Bool(host.look_through_shot())),
			]));
			if pose.truthy() {
				self.domain.host.set_poser_camera(&pose);
			}
			self.ctl.ik_mode = true;
			let text = if self.motion().is_some() {
				self.ko("Pose mode — preview the correction, then apply it to the selected motion block", "포즈 모드 — 보정을 미리 본 뒤 선택한 모션 구간에 적용하세요", None)
			} else {
				self.ko("Pose mode — drag handles in the main view; the shot camera stays frozen in the inset", "포즈 모드 — 메인 뷰에서 핸들을 드래그하세요. 샷 카메라는 인셋에 고정됩니다", None)
			};
			self.domain.host.notify(&text);
			return Ok(());
		}
		if !self.apply_pending_ik_edit()? {
			let text = self.ko("Pose mode off — keyed poses keep playing", "포즈 모드 꺼짐 — 키로 찍은 포즈는 계속 재생됩니다", None);
			self.domain.host.notify(&text);
		}
		self.leave_ik_mode();
		Ok(())
	}

	/// ikSolve(kind, trackId, target, input): a drag tick, routed by handle kind (chain, mid, swing, body, fk, finger,
	/// poser). `input_rig`: the rig the drag layer was built on (a drag on a rig no longer on screen is dropped).
	pub fn ik_solve(&mut self, kind: &str, track_id: &str, target: DragTarget, input_rig: Option<&str>, bypass: bool) {
		let active = self.active_id();
		if self.ctl.ik_drag.as_ref().is_some_and(|d| d.get("characterId").str() != active) || input_rig.is_some_and(|r| Some(r.to_string()) != self.domain.host.active_rig_ref()) {
			return;
		}
		let state = self.domain.live_ik();
		let chains = state.get("chains").clone();
		let fk_joints = state.get("fkJoints").clone();
		if self.ctl.ik_drag.is_none() {
			let pending = self.ctl.pending_ik_edit.clone();
			let tl = self.domain.host.tl_frame();
			self.ctl.ik_pre_drag = Some(match pending.clone() {
				Some(p) => p,
				None => PreDrag {
					character_id: active.clone(),
					before_frame: tl,
					source_layer: self.domain.layer_ref(&active),
					rig: self.domain.host.active_rig_ref(),
					motion: self.motion(),
					before_rig: self.domain.host.snapshot_export_rig(&active),
					before_keys: self.snapshot_ik_keys(&state),
					before_tracked: state.get("tracked").clone(),
					before_targets: state.get("targets").clone(),
					before_plants: state.get("plants").clone(),
					frame: tl,
					start_frame: 0.0,
					end_frame: 0.0,
					ids: Vec::new(),
					candidate_keys: None,
				},
			});
			let ids = TVal::Set(pending.map(|p| p.ids).unwrap_or_default());
			self.ctl.ik_drag = Some(js::obj(vec![("frame", js::n(tl)), ("ids", ids)]));
		}
		let tl = self.domain.host.tl_frame();
		let record = self.domain.lanes.ik_drag_record(self.ctl.ik_drag.as_ref().unwrap(), tl);
		self.ctl.ik_drag = Some(js::with(&record, vec![("characterId", js::s(&active))]));
		let me: *mut Motion = self;
		// SAFETY: touch is called by the solvers synchronously while no other borrow of the controller is live
		let mut touch = |id: &str| unsafe {
			let m = &mut *me;
			let mut live = m.domain.live_ik();
			let mut rec = m.ctl.ik_drag.take().unwrap_or(TVal::Null);
			m.domain.lanes.ik_drag_touch(&mut live, &mut rec, id);
			m.ctl.ik_drag = Some(rec);
			m.domain.set_live_ik(live);
		};
		if kind == "poser" {
			if let DragTarget::Poser(write) = target {
				write(&mut touch);
			}
			return;
		}
		let clamp_args = |target: &TVal, m: &Motion| -> TVal {
			js::obj(vec![
				("kind", js::s(kind)),
				("trackId", js::s(track_id)),
				("targetWorld", target.clone()),
				("bodyContact", TVal::Bool(m.ctl.body_contact)),
				("chains", chains.clone()),
				("record", m.ctl.ik_drag.clone().unwrap_or(TVal::Null)),
				("bypass", TVal::Bool(bypass)),
				("allow", m.domain.layer(&active).get("take").get("source").get("spec").get("checks").get("allow").clone()),
			])
		};
		match (kind, target) {
			("finger", DragTarget::Finger(t)) => {
				let finger = js::map_get(&self.domain.lanes.fingers_of(&fk_joints), &js::s(track_id)).cloned().unwrap_or(TVal::Undef);
				let lanes: *const dyn Lanes = &*self.domain.lanes;
				unsafe { (*lanes).solve_finger_gesture(&finger, &t, &mut touch) };
			}
			("chain", DragTarget::Point(p)) => {
				let Some(chain) = js::map_get(&chains, &js::s(track_id)).cloned() else { return };
				touch(track_id);
				let clamped = self.domain.lanes.clamp_drag_target(&clamp_args(&TVal::V3(p), self));
				let mut live = self.domain.live_ik();
				if let TVal::Obj(f) = &mut live {
					if let Some((_, m)) = f.iter_mut().find(|(n, _)| n == "targets") {
						js::map_set(m, js::s(track_id), TVal::V3(clamped));
					}
				}
				self.domain.set_live_ik(live);
				self.domain.lanes.solve_drag_target(kind, &chain, clamped);
			}
			("mid", DragTarget::Point(p)) => {
				let Some(chain_id) = self.domain.lanes.mid_track_chain(track_id) else { return };
				let Some(chain) = js::map_get(&chains, &js::s(&chain_id)).cloned() else { return };
				let own = chain.get("track").get("id").str().to_string();
				touch(&own);
				let clamped = self.domain.lanes.clamp_drag_target(&clamp_args(&TVal::V3(p), self));
				self.domain.lanes.solve_drag_target(kind, &chain, clamped);
			}
			("swing", DragTarget::Swing { axis, angle, start_quat, start_parent_quat }) => {
				let Some(chain) = js::map_get(&chains, &js::s(track_id)).cloned() else { return };
				touch(track_id);
				self.domain.lanes.solve_effector_swing(&chain, axis, angle, start_quat, start_parent_quat);
			}
			("body", target) => {
				let Some(joint) = js::map_get(&fk_joints, &js::s(track_id)).cloned() else { return };
				touch(track_id);
				let foot_snap = self.ctl.foot_snap;
				if foot_snap && !self.domain.host.ik_body_drag() && chains.truthy() {
					// the plant points, once, before the first hips move
					let mut live = self.domain.live_ik();
					self.domain.lanes.ik_plant_feet(&chains, &mut live);
					self.domain.set_live_ik(live);
					self.domain.host.set_ik_body_drag(true);
				}
				match target {
					DragTarget::Translate { world_delta, start_local_pos } => {
						if self.ctl.body_contact {
							let hand = js::map_get(&chains, &js::s("leftHand")).cloned().unwrap_or(TVal::Undef);
							self.domain.lanes.solve_hips_translate_to_floor(&joint, world_delta, start_local_pos, 0.0, hand.get("contactHeights"), hand.get("contactRadii"));
						} else {
							self.domain.lanes.solve_hips_translate(&joint, world_delta, start_local_pos);
						}
					}
					DragTarget::Swing { axis, angle, start_quat, start_parent_quat } => self.domain.lanes.solve_swing_angle(&joint, axis, angle, start_quat, start_parent_quat),
					_ => {}
				}
				if foot_snap && chains.truthy() {
					let mut live = self.domain.live_ik();
					self.domain.lanes.ik_solve_planted_feet(&chains, &mut live);
					self.domain.set_live_ik(live);
					touch("leftFoot");
					touch("rightFoot");
				}
				if self.ctl.body_contact && chains.truthy() {
					let lanes: *const dyn Lanes = &*self.domain.lanes;
					let mut write = || unsafe {
						(*lanes).apply_body_contact(&chains, &fk_joints, 0.0, foot_snap);
					};
					let moved = unsafe { (*lanes).chains_changed_by(&chains, &mut write) };
					for id in moved {
						touch(&id);
					}
				}
			}
			(_, DragTarget::Swing { axis, angle, start_quat, start_parent_quat }) => {
				let Some(joint) = js::map_get(&fk_joints, &js::s(track_id)).cloned() else { return };
				touch(track_id);
				self.domain.lanes.solve_swing_angle(&joint, axis, angle, start_quat, start_parent_quat);
			}
			_ => {}
		}
	}

	/// abortIkDrag(inert): the rig back as before the drag; an inert record leaves the rest of the stroke unowned.
	pub fn abort_ik_drag(&mut self, inert: bool) {
		if let Some(pre) = &self.ctl.ik_pre_drag {
			if pre.before_rig.truthy() {
				let image = pre.before_rig.clone();
				self.domain.host.restore_export_rig(&image);
			}
		}
		self.ctl.ik_drag = inert.then(|| js::obj(vec![("characterId", TVal::Null), ("frame", TVal::Null), ("ids", TVal::Set(Vec::new()))]));
		self.ctl.ik_pre_drag = None;
		self.domain.host.set_ik_body_drag(false);
	}

	/// ikDragEnd(): with no take, a key at the playhead; over a take, a fix island (Fix mode on) or the pending
	/// whole-range edit (Fix mode off), applied at once with Auto key.
	pub fn ik_drag_end(&mut self) -> PResult<()> {
		self.domain.host.set_ik_body_drag(false);
		let drag = self.ctl.ik_drag.clone();
		let pre = self.ctl.ik_pre_drag.clone();
		let active = self.active_id();
		if drag.as_ref().is_some_and(|d| d.get("characterId").str() != active) {
			self.abort_ik_drag(false);
			return Ok(());
		}
		self.ctl.ik_drag = None;
		let Some(motion) = self.motion() else {
			let preimage = pre.as_ref().filter(|p| p.character_id == active).map(|p| p.before_rig.clone());
			self.key_ik_pose_at_playhead(None, preimage)?;
			self.ctl.ik_pre_drag = None;
			self.tick();
			return Ok(());
		};
		let Some(drag) = drag else {
			self.ctl.ik_pre_drag = None;
			return Ok(());
		};
		let ids = drag.get("ids").clone();
		if js::arr(&ids).is_empty() {
			self.ctl.ik_pre_drag = None;
			return Ok(());
		}
		let preimage = pre.as_ref().map(|p| p.before_rig.clone()).unwrap_or(TVal::Null);
		let lanes: *const dyn Lanes = &*self.domain.lanes;
		// SAFETY: the lanes are not replaced while a fix island bakes
		if unsafe { (*lanes).bake_fix_island(self, &motion, &drag, &preimage) } {
			self.ctl.ik_pre_drag = None;
			return Ok(());
		}
		let state = self.domain.live_ik();
		let frame = drag.get("frame").num();
		let active_c = active.clone();
		let (host, l) = (&mut self.domain.host, &self.domain.lanes);
		let mut raw = |_rig: &TVal, at: f64| host.pose_member_at_frame(&active_c, Some(&motion), None, at, None);
		let keyed = l.bake_ik_drag_key(state.get("chains"), state.get("fkJoints"), frame, &ids, Some(&mut raw));
		if !keyed.truthy() {
			self.ctl.ik_pre_drag = None;
			return Ok(());
		}
		let Some(before) = self.ctl.ik_pre_drag.clone() else { return Ok(()) };
		let (start, end) = match &self.ctl.pending_ik_edit {
			Some(p) => (p.start_frame, p.end_frame),
			None => self.selected_ik_range(),
		};
		let mut next = self.domain.lanes.copy_physics_keys(&before.before_keys);
		let (host, l) = (&mut self.domain.host, &self.domain.lanes);
		let mut raw = |_rig: &TVal, at: f64| host.pose_member_at_frame(&active_c, Some(&motion), None, at, None);
		let boundaries = l.bake_ik_drag_range(state.get("chains"), state.get("fkJoints"), &keyed, start, end, &ids, &mut raw);
		for (at, entry) in js::map_entries(&boundaries).to_vec() {
			if !entry.truthy() {
				continue;
			}
			if js::map_get(&next, &at).is_none() {
				js::map_set(&mut next, at.clone(), TVal::Map(Vec::new()));
			}
			let frame_entry = js::map_get_mut(&mut next, &at).unwrap();
			for (track, key) in js::map_entries(&entry) {
				js::map_set(frame_entry, track.clone(), js::with(key, vec![("blend", js::n(IK_CORRECTION_BLEND_FRAMES))]));
			}
		}
		let mut all_ids = js::arr(&ids).to_vec();
		all_ids.dedup();
		self.ctl.pending_ik_edit = Some(PreDrag { frame, start_frame: start, end_frame: end, ids: all_ids, candidate_keys: Some(next), ..before });
		self.tick();
		if self.ctl.auto_key {
			self.apply_pending_ik_edit()?;
		}
		Ok(())
	}

	/// keyIkPoseAtPlayhead(dragIds, preimage): the tracked parts at the playhead as a key (nothing tracked: no key).
	pub fn key_ik_pose_at_playhead(&mut self, drag_ids: Option<&TVal>, preimage: Option<TVal>) -> PResult<Option<Receipt>> {
		let id = self.active_id();
		let frame = self.domain.host.tl_frame();
		self.bake_current_key(&id, frame, drag_ids, preimage)
	}

	/// ikAddKeyframe(): the Key button.
	pub fn ik_add_keyframe(&mut self) -> PResult<()> {
		if !self.ctl.ik_chains.truthy() {
			return Ok(());
		}
		if self.key_ik_pose_at_playhead(None, None)?.is_none() {
			return Ok(());
		}
		let f = js::num_text(self.domain.host.tl_frame());
		let text = self.ko(&format!("Full-body IK key at frame {f}"), &format!("{f}프레임에 전신 IK 키를 추가했어요"), Some(&format!("已在第 {f} 帧添加全身 IK 关键帧")));
		self.domain.host.notify(&text);
		Ok(())
	}

	/// ikDeleteKeyframe(frame): the Full-Body lane's delete.
	pub fn ik_delete_keyframe(&mut self, frame: f64) -> Receipt {
		let live = self.domain.live_ik();
		if !js::map_has(live.get("keys"), &js::n(frame)) {
			return Receipt { ok: true, code: None, message: None, output: TVal::Null, history_entry_id: None, tx_id: None };
		}
		let id = self.active_id();
		self.bus_run("character.removeIkKey", &js::obj(vec![("characterId", js::s(&id)), ("frame", js::n(frame))]))
	}

	/// ikMoveKeyframe(from, to): a key dragged along the lane (one gesture transaction).
	pub fn ik_move_keyframe(&mut self, from: f64, to: f64) -> PResult<bool> {
		let id = self.active_id();
		let keys = self.domain.layer(&id).get("ikKeys").clone();
		let has = |f: f64| js::arr(&keys).iter().any(|r| r.get("frame").num() == f);
		if from == to || !has(from) || has(to) {
			let t = js::num_text(to);
			let text = self.ko(&format!("Frame {t} already has an IK key or is not a valid drag source"), &format!("{t}프레임에 이미 IK 키가 있거나 드래그 원본이 올바르지 않습니다"), None);
			self.domain.host.notify(&text);
			return Ok(false);
		}
		self.edit("ik.moveKey", &js::obj(vec![("characterId", js::s(&id)), ("from", js::n(from)), ("to", js::n(to))]))?;
		Ok(true)
	}

	/// ikApplyPoseAsKey(pose): over a loaded take in Pose mode, a pose pick keys the whole body (ik.applyPose).
	pub fn ik_apply_pose_as_key(&mut self, pose: &TVal) -> PResult<bool> {
		if self.domain.host.active_rig_ref().is_none() || self.motion().is_none() {
			return Ok(false);
		}
		let id = self.active_id();
		let frame = self.domain.host.tl_frame();
		self.run("ik.applyPose", &js::obj(vec![("characterId", js::s(&id)), ("frame", js::n(frame)), ("pose", pose.clone())]))?;
		Ok(true)
	}
}

fn same_take(a: &Option<Arc<TVal>>, b: &Option<Arc<TVal>>) -> bool {
	match (a, b) {
		(Some(x), Some(y)) => Arc::ptr_eq(x, y),
		(None, None) => true,
		_ => false,
	}
}

// ------------------------------------------------------------------------------------------------------------------
// The trace check
// ------------------------------------------------------------------------------------------------------------------

/// The functions createMotionDomain's object carries (the JS answers them as closures; here they are the methods of
/// [`MotionDomain`] and [`Motion`]).
pub const DOMAIN_API: &[&str] = &[
	"read", "write", "layer", "writeLayer", "motionFor", "fullMotionFor", "visibleMotion", "snapshotTake", "project", "setKeys", "setRangePinState", "bakeRangePin",
	"removePin", "editKeys", "setKey", "poseRig", "poseRigAt", "keyAll", "setPlacementKey", "replace", "clear", "run", "edit", "beginGesture", "finishGesture",
	"beginAction", "bakeCurrentKey", "keyPose", "moveKey", "liveIkStates", "bindRender", "viewRevision", "canUndo", "stepHistory", "document", "sceneSlice", "publish",
	"commitDraft", "switchLayer", "snapshotLegacy", "snapshotTarget", "removeLayer", "load", "dispose",
];
/// The document store's functions (document-store.js).
pub const STORE_API: &[&str] = &["owns", "read", "write", "beginAction", "recordAction", "dispose", "undo", "redo", "canUndo", "canRedo", "getSnapshot", "subscribe", "isRetained", "history", "depths"];

/// The object createMotionDomain answers, as a trace value.
pub fn api_shape() -> TVal {
	let fns = |names: &[&str]| TVal::Obj(names.iter().map(|n| (n.to_string(), TVal::Fn(n.to_string()))).collect());
	let mut out = vec![("documentStore".to_string(), fns(STORE_API))];
	if let TVal::Obj(f) = fns(DOMAIN_API) {
		out.extend(f);
	}
	TVal::Obj(out)
}

/// A host over a traced call: the cast as given, no rigs; what the page answered is taken from the recording.
struct TraceHost {
	states: Vec<(String, TVal)>,
	detached: TVal,
	loaded: Option<String>,
}

/// refuseRigOnly where no model is imported (the traced and tested casts): a capsule figure's refusal
/// (character-kind.js kindRefusal, English).
fn refuse_capsule(character: &TVal, feature: &str) -> PResult<()> {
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
	fail("TARGET_NOT_READY", format!("Capsule figures have no rig - {label} works on rigged characters only."))
}

/// CHARACTER_MODEL_LABELS of an English page in the cube look (the JS in Node launches in it).
fn english_cube_label(model: &str) -> Option<String> {
	match model {
		"y-bot-tpose" => Some("Y Bot (old)".to_string()),
		"x-bot-tpose" => Some("Cube figure".to_string()),
		"proxy-figure" => Some("Capsule figure".to_string()),
		_ => None,
	}
}

impl MotionHost for TraceHost {
	fn model_label(&self, model: &str) -> Option<String> {
		english_cube_label(model)
	}
	fn refuse_rig_only(&self, character: &TVal, feature: &str) -> PResult<()> {
		refuse_capsule(character, feature)
	}
	fn current_frame(&self) -> f64 {
		0.0
	}
	fn rig(&self, _id: &str) -> Option<TVal> {
		None
	}
	fn rig_ids(&self) -> Vec<String> {
		Vec::new()
	}
	fn register_cast_rigs(&mut self, entries: &TVal) -> TVal {
		trace::answer("character-rig.js#registerCastRigs").filter(|v| !v.is_nullish()).unwrap_or_else(|| entries.clone())
	}
	fn cast_rows(&self) -> TVal {
		TVal::Arr(Vec::new())
	}
	fn ik_states(&mut self) -> &mut Vec<(String, TVal)> {
		&mut self.states
	}
	fn live_ik_id(&self) -> Option<String> {
		None
	}
	fn set_live_ik_id(&mut self, _id: String) {}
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
		None
	}
	fn read_studio_state(&self) -> TVal {
		TVal::Obj(Vec::new())
	}
	fn studio_action_declaration(&self, id: &str) -> cc_doc::json::Value {
		cc_doc::json::Value::obj(vec![("id", cc_doc::json::Value::str(id))])
	}
}

/// createMotionDomain(appContext, characters) on a recorded call: the domain over the recorded cast, its functions.
pub fn create_motion_domain(_app_context: &TVal, characters: &TVal) -> TVal {
	let host = TraceHost { states: Vec::new(), detached: TVal::Obj(Vec::new()), loaded: None };
	let _domain = MotionDomain::new(Box::new(host), Box::new(CrateLanes), characters);
	api_shape()
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("createMotionDomain", |c: &mut Call| -> Res<TVal> { Ok(create_motion_domain(c.arg(0), c.arg(1))) })];

// ------------------------------------------------------------------------------------------------------------------
// The session check: the recorded Studio sessions' document-only steps replayed on the port
// ------------------------------------------------------------------------------------------------------------------

/// The pose oracle's sessions (`<corpus>/js-a/sessions`, PORT-pose.md): from the cast rows the step before saved
/// (state.doc), the steps that only edit the document (ik.moveKey, ik.removeKey, motion.rangePin.remove, motion.cut,
/// motion.setSegmentSpeed, motion.trim) and the undo and redo after them must give the same receipt and the same
/// cast rows, by the rule of tools/oracle/pose/compare.mjs. Steps that need a solver (drags, keyed poses, range pin
/// bakes) are taken from the recorded state as one undo entry each. Run:
///   CC_POSE_TRACES=<corpus>/traces cargo test --release -j 2 -p cc-pose --lib sessions -- --nocapture
/// `CC_POSE_STANDINS=0` runs the other lanes' functions as they are in this tree (stubs: their steps count as
/// waiting); by default the test runs stand-ins for them (`standins` below), so the domain's own part is measured.
#[cfg(test)]
mod sessions {
	use super::*;
	use cc_doc::json::{self, Value};
	use std::path::PathBuf;
	use std::time::Instant;

	// the measure's six, and the other actions that only edit the document (the review's generated sessions reach them)
	const DOC_ONLY: &[&str] = &["ik.moveKey", "ik.removeKey", "motion.rangePin.remove", "motion.cut", "motion.setSegmentSpeed", "motion.trim", "ik.clearKeys", "motion.clear", "motion.removeSegment", "motion.resetTiming", "ik.setKey", "character.setIkKey"];

	/// The test's page: the recorded cast and studio state of the step before, the IK states project() keeps.
	struct TestHost {
		rows: TVal,
		frame_count: f64,
		active: Option<String>,
		states: Vec<(String, TVal)>,
		detached: TVal,
		live: Option<String>,
		loaded: Option<String>,
		decls: Vec<Value>,
	}

	impl MotionHost for TestHost {
		fn model_label(&self, model: &str) -> Option<String> {
			english_cube_label(model)
		}
		fn refuse_rig_only(&self, character: &TVal, feature: &str) -> PResult<()> {
			refuse_capsule(character, feature)
		}
		fn current_frame(&self) -> f64 {
			0.0
		}
		fn rig(&self, _id: &str) -> Option<TVal> {
			None
		}
		fn rig_ids(&self) -> Vec<String> {
			Vec::new()
		}
		fn cast_rows(&self) -> TVal {
			self.rows.clone()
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
			js::obj(vec![("frameCount", js::n(self.frame_count)), ("characters", self.rows.clone()), ("activeCharacterId", self.active.as_deref().map(js::s).unwrap_or(TVal::Null))])
		}
		fn studio_action_declaration(&self, id: &str) -> Value {
			self.decls.iter().find(|d| d.get("id").and_then(Value::as_str) == Some(id)).cloned().unwrap_or(Value::Null)
		}
	}

	fn corpus() -> Option<PathBuf> {
		let traces = std::env::var_os("CC_POSE_TRACES").map(PathBuf::from)?;
		Some(traces.parent()?.to_path_buf())
	}

	/// compare.mjs canonicalIds: ids the JS draws at random, renamed in the order met.
	fn canonical(v: &TVal, names: &mut Vec<String>) -> TVal {
		fn random_id(s: &str) -> bool {
			let b = s.as_bytes();
			if let Some(rest) = s.strip_prefix("fix-") {
				return (1..=6).contains(&rest.len()) && rest.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase());
			}
			b.len() == 36 && s.char_indices().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_digit() || ('a'..='f').contains(&c) })
		}
		match v {
			TVal::Str(s) if random_id(s) => {
				let i = names.iter().position(|n| n == s).unwrap_or_else(|| {
					names.push(s.clone());
					names.len() - 1
				});
				TVal::Str(format!("<random {i}>"))
			}
			TVal::Arr(a) => TVal::Arr(a.iter().map(|x| canonical(x, names)).collect()),
			TVal::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), canonical(x, names))).collect()),
			_ => v.clone(),
		}
	}

	/// The cast rows as the project file saves them (oracle page.js DOC; document-mirrors.js ikEditsOf, take-source.js
	/// savedTakeSource): the recorded row's cast fields, the port's IK edits and take timing.
	fn doc_of(d: &MotionDomain, recorded_rows: &TVal) -> TVal {
		let rows = d.read();
		TVal::Arr(js::arr(recorded_rows).iter().map(|rec| {
			let row = js::arr(&rows).iter().find(|r| row_id(r) == row_id(rec)).cloned();
			let ik_edits = match &row {
				Some(r) if !js::arr(r.get("ikKeys")).is_empty() || !js::arr(r.get("ikPins")).is_empty() => {
					js::obj(vec![("keys", r.get("ikKeys").clone()), ("pins", js::or(r.get("ikPins"), TVal::Arr(vec![]))), ("pinResiduals", js::or(r.get("ikPinResiduals"), TVal::Arr(vec![])))])
				}
				_ => TVal::Null,
			};
			let take = row.as_ref().map(|r| r.get("take").clone()).unwrap_or(TVal::Null);
			let saved = take.get("source").truthy();
			let out = js::with(rec, vec![
				("ikEdits", ik_edits),
				("takeEdit", if saved { js::or(take.get("edit"), TVal::Null) } else { TVal::Null }),
				("takeBaked", if saved { js::or(take.get("baked"), TVal::Null) } else { TVal::Null }),
				("takeFrames", if saved { js::or(take.get("source").get("spec").get("frames"), TVal::Null) } else { TVal::Null }),
			]);
			// the document a page exports is JSON
			js::from_json(&js::to_json(&out))
		}).collect())
	}

	fn differ(a: &TVal, b: &TVal) -> Option<(String, String)> {
		let (mut na, mut nb) = (Vec::new(), Vec::new());
		trace::same(&canonical(a, &mut na), &canonical(b, &mut nb))
	}

	/// The saved cast entries a project loads with (scenes.js stage characters), from a recorded doc.
	fn entries_of(doc: &TVal) -> TVal {
		TVal::Arr(js::arr(doc).iter().map(|r| {
			let frames = r.get("takeFrames");
			let take = if frames.is_nullish() { TVal::Null } else {
				let mut t = js::obj(vec![
					("schema", js::s("cozyclay.take.v3")),
					("rig", r.get("model").clone()),
					("spec", js::obj(vec![("schema", js::s("cozyclay.motion-spec.v1")), ("frames", frames.clone())])),
					("placement", js::obj(vec![("position", TVal::Arr(vec![r.get("x").clone(), r.get("y").clone(), r.get("z").clone()])), ("yaw", r.get("rot").clone())])),
					("takeId", js::s(&format!("take-{}", row_id(r)))),
				]);
				if !r.get("takeEdit").is_nullish() { js::set(&mut t, "edit", r.get("takeEdit").clone()); }
				if !r.get("takeBaked").is_nullish() { js::set(&mut t, "baked", r.get("takeBaked").clone()); }
				t
			};
			js::with(r, vec![("motionTake", take)])
		}).collect())
	}

	/// The rows' intent from a recorded doc (a solver step's answer): its IK edits and take timing on the port's rows.
	fn rows_from_doc(d: &MotionDomain, doc: &TVal) -> TVal {
		let rows = d.read();
		TVal::Arr(js::arr(&rows).iter().map(|row| {
			let Some(rec) = js::arr(doc).iter().find(|r| row_id(r) == row_id(row)) else { return row.clone() };
			let e = rec.get("ikEdits");
			let field = |k: &str| js::or(e.get(k), TVal::Arr(vec![]));
			let mut take = row.get("take").clone();
			if take.truthy() {
				js::remove(&mut take, "edit");
				js::remove(&mut take, "baked");
				if !rec.get("takeEdit").is_nullish() { js::set(&mut take, "edit", rec.get("takeEdit").clone()); }
				if !rec.get("takeBaked").is_nullish() { js::set(&mut take, "baked", rec.get("takeBaked").clone()); }
			}
			js::with(row, vec![("ikKeys", field("keys")), ("ikPins", field("pins")), ("ikPinResiduals", field("pinResiduals")), ("take", take)])
		}).collect())
	}

	#[derive(Default)]
	struct Tally {
		sessions: usize,
		checked: usize,
		same: usize,
		waiting: Vec<String>,
		differ: Vec<String>,
		by_kind: Vec<(String, usize, usize)>,
		nanos: u128,
		steps_timed: usize,
	}

	fn kind_of(step: &TVal) -> String {
		match step.get("kind").str() {
			"action" => step.get("args").get("id").str().to_string(),
			k => k.to_string(),
		}
	}

	fn run_session(file: &std::path::Path, standins: bool, decls: &[Value], t: &mut Tally) {
		let text = std::fs::read_to_string(file).unwrap();
		let session = js::from_json(&json::parse(&text).unwrap());
		let steps = js::arr(session.get("steps")).to_vec();
		let Some(first) = steps.first() else { return };
		let doc0 = first.get("state").get("doc").clone();
		let active = session.get("setup").get("active");
		let host = TestHost {
			rows: doc0.clone(),
			frame_count: first.get("state").get("editor").get("frameCount").num(),
			active: (!active.is_nullish()).then(|| active.str().to_string()),
			states: Vec::new(),
			detached: TVal::Obj(Vec::new()),
			live: None,
			loaded: None,
			decls: decls.to_vec(),
		};
		let lanes: Box<dyn Lanes> = if standins { Box::new(standins::StandIns { decls: decls.to_vec() }) } else { Box::new(CrateLanes) };
		let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
			let mut h = host;
			h.rows = entries_of(&doc0);
			let mut m = Motion::new(Box::new(h), lanes);
			// the page's cast rows are the saved doc rows
			m.domain.native.dev = true;
			m
		}));
		let mut m = match built {
			Ok(m) => m,
			Err(p) => {
				let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
				// the steps the replay checks: the document-only ones and the undo and redo right after them
				let mut checked = 0;
				let mut after_doc_only = false;
				for s in steps.iter().skip(1) {
					let k = kind_of(s);
					let doc_only = DOC_ONLY.contains(&k.as_str());
					if doc_only || (matches!(k.as_str(), "undo" | "redo") && after_doc_only) {
						checked += 1;
						after_doc_only = true;
					} else {
						after_doc_only = false;
					}
				}
				t.checked += checked;
				for _ in 0..checked {
					t.waiting.push(format!("load: {msg}"));
				}
				return;
			}
		};
		t.sessions += 1;
		let mut last_doc_only = false;
		// The page's undo steps the scene's history across its stores: the motion slice's entries and, when an action
		// made the timeline follow the take (the recorded frame count changed), the shot store's entry after it.
		// true: a motion entry, false: another store's (its undo leaves the cast rows as they are).
		let (mut past, mut future): (Vec<bool>, Vec<bool>) = (Vec::new(), Vec::new());
		for i in 1..steps.len() {
			let (prev, step) = (&steps[i - 1], &steps[i]);
			let kind = kind_of(step);
			let prev_doc = prev.get("state").get("doc").clone();
			let want = step.get("state").get("doc").clone();
			if want.is_nullish() || prev_doc.is_nullish() {
				continue;
			}
			// the step starts from the cast rows the step before saved
			if differ(&doc_of(&m.domain, &prev_doc), &prev_doc).is_some() {
				let rows = rows_from_doc(&m.domain, &prev_doc);
				let rows = m.domain.normalize(&rows);
				m.domain.native.force_present(Arc::new(rows));
				m.domain.settle();
			}
			let host = &mut m.domain.host;
			let _ = host;
			let doc_only = DOC_ONLY.contains(&kind.as_str());
			let history = matches!(kind.as_str(), "undo" | "redo");
			// the studio state of the step before (its frame count, the cast)
			{
				let frames = prev.get("state").get("editor").get("frameCount").num();
				let h: &mut dyn MotionHost = &mut *m.domain.host;
				let _ = h;
				set_host(&mut m, frames);
			}
			if doc_only || (history && last_doc_only) {
				t.checked += 1;
				let start = Instant::now();
				let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
					if doc_only {
						let TVal::Obj(f) = step.get("args") else { unreachable!() };
						let args = TVal::Obj(f.iter().filter(|(k, _)| k != "id").cloned().collect());
						let r = m.bus_run(&kind, &args);
						if r.history_entry_id.is_some() {
							past.push(true);
							future.clear();
						}
						Some(r.to_tval())
					} else if kind == "redo" {
						if !future.is_empty() {
							let motion = future.remove(0);
							past.push(motion);
							if motion {
								let _ = m.step_history(true);
							}
						}
						None
					} else {
						if let Some(motion) = past.pop() {
							future.insert(0, motion);
							if motion {
								let _ = m.step_history(false);
							}
						}
						None
					}
				}));
				let took = start.elapsed().as_nanos();
				let entry = match t.by_kind.iter_mut().find(|(k, ..)| *k == kind) {
					Some(e) => e,
					None => {
						t.by_kind.push((kind.clone(), 0, 0));
						t.by_kind.last_mut().unwrap()
					}
				};
				entry.1 += 1;
				match out {
					Err(p) => {
						let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
						t.waiting.push(format!("{kind}: {msg}"));
						// the port cannot go on from a stub: the session's later steps start from the recording
						m.domain.native = DocumentStore::new((*m.domain.read()).clone());
						continue;
					}
					Ok(receipt) => {
						t.nanos += took;
						t.steps_timed += 1;
						let name = file.file_name().unwrap().to_string_lossy().to_string();
						let got_doc = doc_of(&m.domain, &want);
						let d = receipt.as_ref().and_then(|r| differ(step.get("receipt"), r).map(|(p, w)| format!("receipt {p}: {w}"))).or_else(|| differ(&want, &got_doc).map(|(p, w)| format!("doc {p}: {w}")));
						match d {
							None => {
								t.same += 1;
								entry.2 += 1;
							}
							Some(why) => t.differ.push(format!("{name} step {i} {kind}: {why}")),
						}
					}
				}
				last_doc_only = doc_only || last_doc_only;
				if doc_only && step.get("state").get("editor").get("frameCount") != prev.get("state").get("editor").get("frameCount") {
					past.push(false);
					future.clear();
				}
			} else {
				last_doc_only = false;
				// a step the solver made (or a step that changed nothing): its document as the answer, one undo entry
				if differ(&want, &prev_doc).is_some() {
					let rows = rows_from_doc(&m.domain, &want);
					let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
						let s = m.domain.begin_action(None).unwrap();
						m.domain.run_in(s, |d| d.publish(&rows).map(|_| ())).unwrap();
						m.domain.commit_action(s).unwrap()
					}));
					match ok {
						Ok(Some(_)) => {
							past.push(true);
							future.clear();
						}
						Ok(None) => {}
						Err(_) => m.domain.native = DocumentStore::new((*m.domain.read()).clone()),
					}
				}
				if !history && step.get("state").get("editor").get("frameCount") != prev.get("state").get("editor").get("frameCount") {
					past.push(false);
					future.clear();
				}
			}
		}
	}

	fn set_host(m: &mut Motion, frames: f64) {
		// TestHost is the only host here: reach it through a raw pointer of the box's content
		let h: *mut dyn MotionHost = &mut *m.domain.host;
		let h = h as *mut TestHost;
		unsafe { (*h).frame_count = frames };
	}

	#[test]
	fn sessions() {
		let Some(corpus) = corpus() else {
			eprintln!("CC_POSE_TRACES is not set: no sessions to check");
			return;
		};
		// CC_POSE_SESSIONS: another folder of sessions in the same format (the generated ones of the review)
		let dir = std::env::var_os("CC_POSE_SESSIONS").map(PathBuf::from).unwrap_or_else(|| corpus.join("js-a").join("sessions"));
		let decls_file = PathBuf::from(std::env::var("CC_POSE_DECLARATIONS").unwrap_or_else(|_| corpus.parent().unwrap().join("pose-domain").join("declarations.json").to_string_lossy().to_string()));
		let decls = std::fs::read_to_string(&decls_file).ok().and_then(|t| json::parse(&t).ok());
		let all: Vec<Value> = decls.as_ref().and_then(|d| d.get("declarations")).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
		let standins = std::env::var("CC_POSE_STANDINS").map(|v| v != "0").unwrap_or(true);
		std::panic::set_hook(Box::new(|_| {}));
		let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| {
			let n = p.file_name().unwrap().to_string_lossy();
			n.ends_with(".json") && !n.ends_with(".keys.json") && !n.ends_with(".fixoff.json")
		}).collect();
		files.sort();
		let mut t = Tally::default();
		for f in &files {
			run_session(f, standins, &all, &mut t);
		}
		let _ = std::panic::take_hook();
		println!("sessions: {} of {} replayed ({}), steps checked {}, the same {}, differ {}, waiting on another lane {}", t.sessions, files.len(), if standins { "stand-ins for the other lanes" } else { "the other lanes as they are" }, t.checked, t.same, t.differ.len(), t.waiting.len());
		for (k, n, s) in &t.by_kind {
			println!("  {k}: {s} of {n} the same");
		}
		if t.steps_timed > 0 {
			println!("  time: {:.1} us a step over {} steps (release)", t.nanos as f64 / 1000.0 / t.steps_timed as f64, t.steps_timed);
		}
		let mut waits: Vec<(String, usize)> = Vec::new();
		for w in &t.waiting {
			let key = w.chars().take(160).collect::<String>();
			match waits.iter_mut().find(|(k, _)| *k == key) {
				Some(e) => e.1 += 1,
				None => waits.push((key, 1)),
			}
		}
		for (w, n) in &waits {
			println!("  waiting x{n}: {w}");
		}
		for d in t.differ.iter().take(30) {
			println!("  differ: {d}");
		}
		if standins {
			assert_eq!(t.same + t.waiting.len(), t.checked, "a document-only step differs");
		}
	}

	#[test]
	fn declarations_are_the_js_text() {
		let Some(corpus) = corpus() else { return };
		let file = corpus.parent().unwrap().join("pose-domain").join("declarations.json");
		let Ok(text) = std::fs::read_to_string(&file) else {
			eprintln!("no {}: skipped", file.display());
			return;
		};
		let dump = json::parse(&text).unwrap();
		let all = dump.get("declarations").and_then(Value::as_arr).unwrap();
		let timing = dump.get("timing").and_then(Value::as_arr).unwrap();
		// the parts other modules own, from the JS: motion.set's input before its characterId override, studio actions
		let set = all.iter().find(|d| d.get("id").and_then(Value::as_str) == Some("motion.set")).unwrap();
		let mut set_input = set.get("input").unwrap().clone();
		if let Some(Value::Arr(vs)) = set_input.get_mut("oneOf") {
			for v in vs.iter_mut() {
				if let Some(p) = v.get_mut("properties") {
					p.set("characterId", Value::Str("placeholder".into()));
				}
			}
		}
		let studio = |id: &str| all.iter().find(|d| d.get("id").and_then(Value::as_str) == Some(id)).cloned().unwrap();
		let ours = crate::m::commands_motion::declarations(&set_input, timing, &studio);
		let a = Value::Arr(ours).to_json();
		let b = Value::Arr(all.to_vec()).to_json();
		println!("declarations: {} bytes, the JS {} bytes, {}", a.len(), b.len(), if a == b { "the same" } else { "DIFFER" });
		assert_eq!(a, b);
	}

	/// Stand-ins for the other lanes' functions this measure reaches, read from their JS (motion-intent-codec.js,
	/// motion3/take-edit.js, commands/motion-timing.js, motion/fix-keys.js, motion/range-pin.js takePinKeys, ik.js
	/// createIkState, ikKeyframes, ikRemoveKeyframe) so the domain's own part can be measured before pose-bind binds
	/// the lanes. The compiled take is answered from the recorded state (its frame count). Test code only.
	mod standins {
		use super::super::*;
		use crate::m::commands_motion::Registry;
		use cc_doc::json::Value;

		pub struct StandIns {
			pub decls: Vec<Value>,
		}

		fn finite(v: &TVal, names: &[&str]) -> bool {
			matches!(v, TVal::Obj(_)) && names.iter().all(|n| matches!(v.get(n), TVal::Num(x) if x.is_finite()))
		}
		fn quat(v: &TVal) -> Option<TVal> {
			if !finite(v, &["x", "y", "z", "w"]) {
				return None;
			}
			let q = [v.get("x").num(), v.get("y").num(), v.get("z").num(), v.get("w").num()];
			// THREE.Quaternion.normalize: times the reciprocal of the length (a saved key read again moves in its last bits)
			let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
			Some(TVal::Quat(if l == 0.0 { [0.0, 0.0, 0.0, 1.0] } else { let r = 1.0 / l; [q[0] * r, q[1] * r, q[2] * r, q[3] * r] }))
		}
		fn vec3(v: &TVal) -> Option<TVal> {
			finite(v, &["x", "y", "z"]).then(|| TVal::V3([v.get("x").num(), v.get("y").num(), v.get("z").num()]))
		}
		fn all(list: &TVal, read: fn(&TVal) -> Option<TVal>) -> Option<TVal> {
			let TVal::Arr(a) = list else { return None };
			a.iter().map(read).collect::<Option<Vec<_>>>().map(TVal::Arr)
		}
		fn plain_q(q: &TVal) -> TVal {
			match q {
				TVal::Quat(a) => js::obj(vec![("x", js::n(a[0])), ("y", js::n(a[1])), ("z", js::n(a[2])), ("w", js::n(a[3]))]),
				_ => js::obj(vec![("x", q.get("x").clone()), ("y", q.get("y").clone()), ("z", q.get("z").clone()), ("w", q.get("w").clone())]),
			}
		}
		fn plain_v(p: &TVal) -> TVal {
			match p {
				TVal::V3(a) => js::obj(vec![("x", js::n(a[0])), ("y", js::n(a[1])), ("z", js::n(a[2]))]),
				_ => js::obj(vec![("x", p.get("x").clone()), ("y", p.get("y").clone()), ("z", p.get("z").clone())]),
			}
		}
		fn optional(key: &TVal, out: &mut Vec<(&'static str, TVal)>, decode: bool) {
			if decode {
				if key.get("baseQ").truthy() {
					if let Some(v) = all(key.get("baseQ"), quat) { out.push(("baseQ", v)); }
				}
				if key.get("basePos").truthy() {
					if let Some(v) = vec3(key.get("basePos")) { out.push(("basePos", v)); }
				}
				if key.get("chainP").truthy() {
					if let Some(v) = all(key.get("chainP"), vec3) { out.push(("chainP", v)); }
				}
			} else {
				if key.get("baseQ").truthy() { out.push(("baseQ", TVal::Arr(js::arr(key.get("baseQ")).iter().map(plain_q).collect()))); }
				if key.get("basePos").truthy() { out.push(("basePos", plain_v(key.get("basePos")))); }
				if key.get("chainP").truthy() { out.push(("chainP", TVal::Arr(js::arr(key.get("chainP")).iter().map(plain_v).collect()))); }
			}
			if key.get("keepTranslations").truthy() { out.push(("keepTranslations", TVal::Bool(true))); }
			if key.get("correctionRange").truthy() {
				let r = key.get("correctionRange");
				out.push(("correctionRange", js::obj(vec![("start", r.get("start").clone()), ("end", r.get("end").clone())])));
			}
			if !key.get("blend").is_nullish() { out.push(("blend", key.get("blend").clone())); }
			if key.get("pin").truthy() { out.push(("pin", key.get("pin").clone())); }
			if key.get("fix").truthy() { out.push(("fix", js::spread(key.get("fix"), &TVal::Obj(vec![])))); }
		}
		fn readable_pin(pin: &TVal) -> bool {
			let nums = |l: &TVal| matches!(l, TVal::Arr(a) if a.len() == 3 && a.iter().all(|x| matches!(x, TVal::Num(v) if v.is_finite())));
			matches!(pin, TVal::Obj(_)) && matches!(pin.get("id"), TVal::Str(_)) && matches!(pin.get("target"), TVal::Obj(_))
				&& if pin.get("target").get("space").str() == "world" { nums(pin.get("target").get("position")) } else { matches!(pin.get("target").get("objectId"), TVal::Str(_)) && nums(pin.get("target").get("local")) }
		}
		fn list_of(v: &TVal) -> Vec<TVal> {
			match v {
				TVal::Map(e) => e.iter().map(|(_, x)| x.clone()).collect(),
				TVal::Arr(a) => a.clone(),
				_ => vec![],
			}
		}
		fn entries_of(v: &TVal) -> Vec<TVal> {
			match v {
				TVal::Map(e) => e.iter().map(|(k, x)| TVal::Arr(vec![k.clone(), x.clone()])).collect(),
				TVal::Arr(a) => a.clone(),
				_ => vec![],
			}
		}
		fn readable_residual(row: &TVal) -> bool {
			matches!(row, TVal::Arr(_)) && matches!(row.at(0), TVal::Str(_)) && (row.at(1).is_nullish() || matches!(row.at(1), TVal::Arr(a) if a.iter().all(|e| matches!(e, TVal::Obj(_)))))
		}

		// ---- motion3/take-edit.js ----
		fn seg_frames(s: &TVal) -> f64 {
			s.get("sourceEnd").num() - s.get("sourceStart").num() + 1.0
		}
		fn tl_frames(s: &TVal) -> f64 {
			1f64.max(js_round(seg_frames(s) / s.get("speed").num()))
		}
		pub fn create_take_edit(frames: f64) -> TVal {
			TVal::Arr(vec![js::obj(vec![("id", js::s("motion-0")), ("sourceStart", js::n(0.0)), ("sourceEnd", js::n(frames - 1.0)), ("speed", js::n(1.0))])])
		}
		pub fn duration(edit: &TVal) -> f64 {
			js::arr(edit).iter().map(tl_frames).sum()
		}
		fn layout(edit: &TVal) -> Vec<TVal> {
			let mut cursor = 0.0;
			js::arr(edit).iter().map(|s| {
				let f = tl_frames(s);
				let item = js::with(s, vec![("timelineStart", js::n(cursor)), ("timelineEnd", js::n(cursor + f - 1.0)), ("timelineFrames", js::n(f))]);
				cursor += f;
				item
			}).collect()
		}
		fn timeline_to_source(edit: &TVal, frame: f64) -> f64 {
			let l = layout(edit);
			let last = l.last().unwrap();
			let at = 0f64.max((if frame.is_finite() { frame } else { 0.0 }).min(last.get("timelineEnd").num()));
			let seg = l.iter().find(|i| at <= i.get("timelineEnd").num()).unwrap_or(last);
			if seg.get("timelineFrames").num() <= 1.0 {
				return seg.get("sourceStart").num();
			}
			seg.get("sourceStart").num() + ((at - seg.get("timelineStart").num()) / (seg.get("timelineFrames").num() - 1.0)) * (seg.get("sourceEnd").num() - seg.get("sourceStart").num())
		}
		fn source_to_timeline(edit: &TVal, source: f64) -> Option<f64> {
			let l = layout(edit);
			let seg = l.iter().find(|i| source >= i.get("sourceStart").num() && source <= i.get("sourceEnd").num())?;
			if seg.get("sourceEnd").num() == seg.get("sourceStart").num() {
				return Some(seg.get("timelineStart").num());
			}
			Some(js_round(seg.get("timelineStart").num() + ((source - seg.get("sourceStart").num()) / (seg.get("sourceEnd").num() - seg.get("sourceStart").num())) * (seg.get("timelineFrames").num() - 1.0)))
		}
		fn remap_frame_keys(keys: &TVal, previous: &TVal, next: &TVal) -> TVal {
			let mut sorted = js::arr(keys).to_vec();
			sorted.sort_by(|a, b| a.get("frame").num().partial_cmp(&b.get("frame").num()).unwrap());
			let mut out: Vec<(f64, TVal)> = Vec::new();
			for key in sorted {
				if let Some(f) = source_to_timeline(next, timeline_to_source(previous, key.get("frame").num())) {
					if !out.iter().any(|(g, _)| *g == f) {
						out.push((f, js::with(&key, vec![("frame", js::n(f))])));
					}
				}
			}
			TVal::Arr(out.into_iter().map(|(_, k)| k).collect())
		}
		fn split(edit: &TVal, frame: f64) -> TVal {
			let l = layout(edit);
			let cut = js_round(frame);
			if cut <= 0.0 || cut >= duration(edit) {
				return edit.clone();
			}
			let Some(index) = l.iter().position(|s| cut > s.get("timelineStart").num() && cut <= s.get("timelineEnd").num()) else { return edit.clone() };
			let seg = &l[index];
			let sc = (seg.get("sourceStart").num() + 1.0).max(seg.get("sourceEnd").num().min(js_round(timeline_to_source(edit, cut))));
			if sc > seg.get("sourceEnd").num() {
				return edit.clone();
			}
			let id = seg.get("id").str();
			let mut next = js::arr(edit).to_vec();
			next.splice(index..index + 1, [
				js::obj(vec![("id", js::s(&format!("{id}-a"))), ("sourceStart", seg.get("sourceStart").clone()), ("sourceEnd", js::n(sc - 1.0)), ("speed", seg.get("speed").clone())]),
				js::obj(vec![("id", js::s(&format!("{id}-b"))), ("sourceStart", js::n(sc)), ("sourceEnd", seg.get("sourceEnd").clone()), ("speed", seg.get("speed").clone())]),
			]);
			TVal::Arr(next)
		}
		fn trim(edit: &TVal, start: &TVal, end: &TVal) -> Result<TVal, String> {
			let d = duration(edit);
			let int = |v: &TVal| matches!(v, TVal::Num(x) if x.fract() == 0.0 && x.is_finite());
			let (s, e) = (start.num(), end.num());
			if !int(start) || !int(end) || s < 0.0 || e >= d || s > e {
				return Err(format!("trim range {}..{} is outside 0..{}", js::num_text(s), js::num_text(e), js::num_text(d - 1.0)));
			}
			Ok(TVal::Arr(layout(edit).iter().filter_map(|seg| {
				let from = s.max(seg.get("timelineStart").num());
				let to = e.min(seg.get("timelineEnd").num());
				if from > to {
					return None;
				}
				let ss = seg.get("sourceStart").num().max((timeline_to_source(edit, from) - 1e-9).ceil());
				let se = seg.get("sourceEnd").num().min((timeline_to_source(edit, to) + 1e-9).floor());
				(ss <= se).then(|| js::obj(vec![("id", js::s(&format!("{}-t{}", seg.get("id").str(), js::num_text(ss)))), ("sourceStart", js::n(ss)), ("sourceEnd", js::n(se)), ("speed", seg.get("speed").clone())]))
			}).collect()))
		}
		fn normalize_speed(speed: f64) -> f64 {
			let x = js_round(speed / 0.1) * 0.1;
			format!("{x:.1}").parse().unwrap()
		}
		fn is_identity(edit: &TVal, frames: f64) -> bool {
			let a = js::arr(edit);
			!edit.truthy() || (a.len() == 1 && a[0].get("sourceStart").num() == 0.0 && a[0].get("sourceEnd").num() == frames - 1.0 && a[0].get("speed").num() == 1.0)
		}
		fn layout_out(edit: &TVal) -> TVal {
			TVal::Arr(layout(edit))
		}

		impl Lanes for StandIns {
			fn same_motion_intent(&self, a: &TVal, b: &TVal) -> bool {
				js::stringify(a) == js::stringify(b)
			}
			fn empty_motion_layer(&self, id: &str) -> TVal {
				let e = || TVal::Arr(vec![]);
				js::obj(vec![("id", js::s(id)), ("take", TVal::Null), ("fullTake", TVal::Null), ("ikKeys", e()), ("ikPins", e()), ("ikPinResiduals", e()), ("committedIkEdits", e()), ("takeRecipe", TVal::Null), ("takeVersions", e())])
			}
			fn encode_motion_keys(&self, keys: &TVal) -> TVal {
				let mut rows: Vec<(TVal, TVal)> = js::map_entries(keys).to_vec();
				rows.sort_by(|(a, _), (b, _)| a.num().partial_cmp(&b.num()).unwrap_or(std::cmp::Ordering::Equal));
				TVal::Arr(rows.into_iter().map(|(frame, tracks)| {
					let t = js::map_entries(&tracks).iter().map(|(track, key)| {
						let mut f: Vec<(&'static str, TVal)> = Vec::new();
						if key.get("q").truthy() { f.push(("q", TVal::Arr(js::arr(key.get("q")).iter().map(plain_q).collect()))); }
						if key.get("p").truthy() { f.push(("p", plain_v(key.get("p")))); }
						optional(key, &mut f, false);
						(track.str().to_string(), TVal::Obj(f.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
					}).collect();
					js::obj(vec![("frame", frame), ("tracks", TVal::Obj(t))])
				}).collect())
			}
			fn decode_motion_keys(&self, rows: &TVal) -> TVal {
				let mut out = TVal::Map(vec![]);
				for row in js::arr(rows) {
					if !(matches!(row, TVal::Obj(_)) && matches!(row.get("frame"), TVal::Num(x) if x.is_finite()) && matches!(row.get("tracks"), TVal::Obj(_))) {
						continue;
					}
					let mut tracks = TVal::Map(vec![]);
					if let TVal::Obj(f) = row.get("tracks") {
						for (track, key) in f {
							if !matches!(key, TVal::Obj(_)) {
								continue;
							}
							let mut k: Vec<(&'static str, TVal)> = vec![
								("q", if key.get("q").truthy() { all(key.get("q"), quat).unwrap_or(TVal::Null) } else { TVal::Null }),
								("p", if key.get("p").truthy() { vec3(key.get("p")).unwrap_or(TVal::Null) } else { TVal::Null }),
							];
							optional(key, &mut k, true);
							js::map_set(&mut tracks, js::s(track), TVal::Obj(k.into_iter().map(|(a, b)| (a.to_string(), b)).collect()));
						}
					}
					js::map_set(&mut out, row.get("frame").clone(), tracks);
				}
				out
			}
			fn clone_range_pin(&self, pin: &TVal) -> TVal {
				let t = pin.get("target");
				let target = if t.get("space").str() == "world" {
					js::obj(vec![("space", js::s("world")), ("position", t.get("position").clone())])
				} else {
					js::obj(vec![("space", js::s("object")), ("objectId", t.get("objectId").clone()), ("local", t.get("local").clone())])
				};
				js::with(pin, vec![("target", target)])
			}
			fn encode_range_pins(&self, pins: &TVal) -> TVal {
				TVal::Arr(list_of(pins).iter().filter(|p| readable_pin(p)).map(|p| self.clone_range_pin(p)).collect())
			}
			fn decode_range_pins(&self, rows: &TVal) -> TVal {
				let mut out = TVal::Map(vec![]);
				for p in list_of(rows).iter().filter(|p| readable_pin(p)) {
					js::map_set(&mut out, p.get("id").clone(), self.clone_range_pin(p));
				}
				out
			}
			fn encode_range_pin_residuals(&self, values: &TVal) -> TVal {
				TVal::Arr(entries_of(values).iter().filter(|r| readable_residual(r)).map(|r| TVal::Arr(vec![r.at(0).clone(), TVal::Arr(js::arr(r.at(1)).iter().map(|e| js::spread(e, &TVal::Obj(vec![]))).collect())])).collect())
			}
			fn decode_range_pin_residuals(&self, rows: &TVal) -> TVal {
				let mut out = TVal::Map(vec![]);
				for r in entries_of(rows).iter().filter(|r| readable_residual(r)) {
					js::map_set(&mut out, r.at(0).clone(), TVal::Arr(js::arr(r.at(1)).iter().map(|e| js::spread(e, &TVal::Obj(vec![]))).collect()));
				}
				out
			}
			fn take_source(&self, _take: &TVal, _scene_objects: &TVal) -> TVal {
				TVal::Null
			}
			fn normalize_take_source(&self, value: &TVal) -> TVal {
				if matches!(value, TVal::Obj(_)) && value.get("spec").get("frames").num().is_finite() { value.clone() } else { TVal::Null }
			}
			fn compile_take_source(&self, source: &TVal) -> Result<TVal, String> {
				// the answer of the recorded state: the take's frame count
				let f = source.get("spec").get("frames").num();
				Ok(js::obj(vec![("frameCount", js::n(f)), ("frames", js::n(f)), ("fps", js::n(24.0))]))
			}
			fn render_take_edit(&self, take: &TVal) -> TVal {
				let e = take.get("edit");
				if !e.truthy() || is_identity(e, take.get("frameCount").num()) {
					return take.clone();
				}
				let d = duration(e);
				js::with(take, vec![("frameCount", js::n(d)), ("frames", js::n(d)), ("editRendered", TVal::Bool(true))])
			}
			fn apply_baked(&self, take: &TVal) -> TVal {
				take.clone()
			}
			fn register_timing(&self, registry: &mut Registry) {
				for d in &self.decls {
					let id = d.get("id").and_then(Value::as_str).unwrap_or("").to_string();
					if !["motion.cut", "motion.setSegmentSpeed", "motion.removeSegment", "motion.trim", "motion.resetTiming"].contains(&id.as_str()) {
						continue;
					}
					let label = d.get("label").and_then(Value::as_str).unwrap_or("").to_string();
					registry.register(d.clone(), std::sync::Arc::new(|_| Ok(())), std::sync::Arc::new(move |m, args| {
						let cid = args.get("characterId").str().to_string();
						crate::m::commands_motion::character_of(m, args.get("characterId"))?;
						let row = m.domain.layer(&cid);
						let full = m.domain.full_motion_for(&cid);
						let (true, Some(full)) = (row.get("take").truthy(), full) else { return fail("TARGET_NOT_READY", "Load a take for this character first.") };
						let frames = full.get("frames").num();
						let previous = if row.get("take").get("edit").truthy() { row.get("take").get("edit").clone() } else { create_take_edit(frames) };
						let segs = js::arr(&previous).iter().map(|s| s.get("id").str().to_string()).collect::<Vec<_>>().join(", ");
						let known = || if js::arr(&previous).iter().any(|s| s.get("id") == args.get("segmentId")) { Ok(()) } else { fail("INVALID_ARGUMENT", format!("No segment {}; segments: {segs}.", args.get("segmentId").str())) };
						let edit = match id.as_str() {
							"motion.cut" => {
								let next = split(&previous, args.get("frame").num());
								if next == previous { return fail("INVALID_RANGE", format!("Frame {} is not inside a segment (0 < frame < {}, not on a segment start).", js::num_text(args.get("frame").num()), js::num_text(duration(&previous)))); }
								next
							}
							"motion.setSegmentSpeed" => {
								known()?;
								let sp = normalize_speed(args.get("speed").num());
								TVal::Arr(js::arr(&previous).iter().map(|s| if s.get("id") == args.get("segmentId") { js::with(s, vec![("speed", js::n(sp))]) } else { s.clone() }).collect())
							}
							"motion.trim" => trim(&previous, args.get("start"), args.get("end")).or_else(|e| fail("INVALID_RANGE", e))?,
							"motion.removeSegment" => {
								known()?;
								if js::arr(&previous).len() < 2 { return fail("INVALID_ARGUMENT", "Use motion.clear to remove the last segment."); }
								TVal::Arr(js::arr(&previous).iter().filter(|s| s.get("id") != args.get("segmentId")).cloned().collect())
							}
							_ => create_take_edit(frames),
						};
						// `edit !== previous`: every edit function answers a new array (a cut that changes nothing was
						// refused above), so a speed set to the one it had still writes and remaps keys past the end
						{
							let mut take = row.get("take").clone();
							js::remove(&mut take, "edit");
							if !is_identity(&edit, frames) { js::set(&mut take, "edit", edit.clone()); }
							let keys = remap_frame_keys(row.get("ikKeys"), &previous, &edit);
							m.domain.write_layer(&cid, vec![("take", take), ("ikKeys", keys)])?;
						}
						Ok(js::obj(vec![("affectedIds", TVal::Arr(vec![js::s(&cid)])), ("summary", js::s(&label)), ("output", js::obj(vec![("frames", js::n(duration(&edit))), ("segments", layout_out(&edit))]))]))
					}));
				}
			}
			fn timing_declarations(&self) -> Vec<Value> {
				vec![]
			}
			fn ensure_range_pin_state(&self, _state: &mut TVal) {}
			fn range_pin_conflict_frames(&self, _d: &TVal, _s: &TVal) -> TVal { unimplemented!() }
			fn overlapping_range_pin(&self, _d: &TVal, _s: &TVal) -> TVal { unimplemented!() }
			fn range_pin_overlap_message(&self, _p: &TVal) -> String { unimplemented!() }
			fn same_range_pin_preview(&self, _a: &TVal, _b: &TVal) -> bool { unimplemented!() }
			fn bake_fix_island(&self, _m: &mut Motion, _t: &Arc<TVal>, _d: &TVal, _p: &TVal) -> bool { unimplemented!() }
			fn convert_band_keys(&self, rows: &TVal, last: f64) -> TVal {
				let band = |k: &TVal| k.get("fix").truthy() && !k.get("fix").get("kf").truthy();
				if !js::arr(rows).iter().any(|r| matches!(r.get("tracks"), TVal::Obj(f) if f.iter().any(|(_, k)| band(k)))) {
					return rows.clone();
				}
				let mut frames: Vec<(f64, TVal)> = js::arr(rows).iter().map(|r| (r.get("frame").num(), js::spread(r.get("tracks"), &TVal::Obj(vec![])))).collect();
				fn put(frames: &mut Vec<(f64, TVal)>, last: f64, frame: f64, track: &str, key: TVal) {
					if frame < 0.0 || frame > last { return; }
					if !frames.iter().any(|(f, _)| *f == frame) { frames.push((frame, TVal::Obj(vec![]))); }
					let e = &mut frames.iter_mut().find(|(f, _)| *f == frame).unwrap().1;
					if !e.get(track).truthy() { js::set(e, track, key); }
				}
				for row in js::arr(rows) {
					let TVal::Obj(f) = row.get("tracks") else { continue };
					for (track, key) in f {
						if !band(key) { continue; }
						let fx = key.get("fix");
						let num_or = |v: &TVal, d: f64| if v.is_nullish() { d } else { v.num() };
						let (before, after) = (num_or(fx.get("before"), 0.0), num_or(fx.get("after"), 0.0));
						let fix = js::obj(vec![("id", fx.get("id").clone()), ("takeId", js::or(fx.get("takeId"), TVal::Null)), ("kf", TVal::Bool(true))]);
						let TVal::Obj(kf) = key else { continue };
						let pose = TVal::Obj(kf.iter().filter(|(k, _)| k != "fix" && k != "blend").cloned().collect());
						let (start, end) = (row.get("frame").num() - before, row.get("frame").num() + after);
						let at = row.get("frame").num();
						let e = &mut frames.iter_mut().find(|(g, _)| *g == at).unwrap().1;
						js::set(e, track, js::with(&pose, vec![("fix", fix.clone())]));
						let hold = fx.get("hold");
						if hold.truthy() {
							put(&mut frames, last, start + before.min(num_or(hold.get("in"), 0.0)), track, js::with(&pose, vec![("fix", fix.clone())]));
							put(&mut frames, last, end - after.min(num_or(hold.get("out"), 0.0)), track, js::with(&pose, vec![("fix", fix.clone())]));
						}
						put(&mut frames, last, start - 1.0, track, js::obj(vec![("fix", js::with(&fix, vec![("rest", TVal::Bool(true))]))]));
						put(&mut frames, last, end + 1.0, track, js::obj(vec![("fix", js::with(&fix, vec![("rest", TVal::Bool(true))]))]));
					}
				}
				frames.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
				TVal::Arr(frames.into_iter().map(|(f, t)| js::obj(vec![("frame", js::n(f)), ("tracks", t)])).collect())
			}
			fn create_ik_state(&self) -> TVal {
				js::obj(vec![("chains", TVal::Null), ("fkJoints", TVal::Null), ("rig", TVal::Null), ("targets", TVal::Map(vec![])), ("keys", TVal::Map(vec![])), ("tracked", TVal::Set(vec![])), ("plants", TVal::Map(vec![]))])
			}
			fn resolve_ik_rig(&self, _rig: &TVal) -> TVal { TVal::Null }
			fn ik_touch(&self, state: &mut TVal, track: &str) {
				if let TVal::Obj(f) = state { if let Some((_, t)) = f.iter_mut().find(|(k, _)| k == "tracked") { js::set_add(t, js::s(track)); } }
			}
			fn ik_keyframes(&self, state: &TVal) -> Vec<f64> {
				let mut f: Vec<f64> = js::map_entries(state.get("keys")).iter().map(|(k, _)| k.num()).collect();
				f.sort_by(|a, b| a.partial_cmp(b).unwrap());
				f
			}
			fn ik_remove_keyframe(&self, state: &mut TVal, frame: f64) {
				js::map_delete(super::super::keys_mut(state), &js::n(frame));
			}
			fn ik_seed_targets(&self, _c: &TVal, _s: &mut TVal) {}
			fn ik_bake_keyframe(&self, _c: &TVal, _s: &mut TVal, _f: f64, _j: &TVal) { unimplemented!() }
			fn ik_evaluate(&self, _c: &TVal, _s: &TVal, _f: f64, _j: &TVal, _b: f64) {}
			fn ik_plant_feet(&self, _c: &TVal, _s: &mut TVal) { unimplemented!() }
			fn ik_solve_planted_feet(&self, _c: &TVal, _s: &mut TVal) { unimplemented!() }
			fn apply_body_contact(&self, _c: &TVal, _j: &TVal, _y: f64, _s: bool) -> bool { unimplemented!() }
			fn solve_effector_swing(&self, _c: &TVal, _a: V3, _g: f64, _q: Q, _p: Q) { unimplemented!() }
			fn solve_swing_angle(&self, _c: &TVal, _a: V3, _g: f64, _q: Q, _p: Q) { unimplemented!() }
			fn solve_hips_translate(&self, _j: &TVal, _d: V3, _s: V3) { unimplemented!() }
			fn solve_hips_translate_to_floor(&self, _j: &TVal, _d: V3, _s: V3, _y: f64, _h: &TVal, _r: &TVal) { unimplemented!() }
			fn mid_track_chain(&self, _t: &str) -> Option<String> { unimplemented!() }
			fn ik_drag_record(&self, _c: &TVal, _f: f64) -> TVal { unimplemented!() }
			fn ik_drag_touch(&self, _s: &mut TVal, _r: &mut TVal, _i: &str) { unimplemented!() }
			fn clamp_drag_target(&self, _a: &TVal) -> V3 { unimplemented!() }
			fn solve_drag_target(&self, _k: &str, _c: &TVal, _t: V3) { unimplemented!() }
			fn chains_changed_by(&self, _c: &TVal, _w: &mut dyn FnMut()) -> Vec<String> { unimplemented!() }
			fn bake_ik_drag_key(&self, _c: &TVal, _j: &TVal, _f: f64, _i: &TVal, _r: Option<&mut dyn FnMut(&TVal, f64)>) -> TVal { unimplemented!() }
			fn bake_ik_drag_range(&self, _c: &TVal, _j: &TVal, _e: &TVal, _s: f64, _x: f64, _i: &TVal, _r: &mut dyn FnMut(&TVal, f64)) -> TVal { unimplemented!() }
			fn copy_physics_keys(&self, k: &TVal) -> TVal { k.clone() }
			fn normalize_range_pin(&self, _s: &TVal, _c: f64) -> PResult<TVal> { unimplemented!() }
			fn range_pin_tracks(&self, _p: &TVal) -> Vec<String> { unimplemented!() }
			fn remove_range_pin_keys(&self, state: &mut TVal, pin_id: &str) -> f64 {
				// range-pin.js takePinKeys
				let keys = super::super::keys_mut(state);
				let mut taken = 0.0;
				if let TVal::Map(e) = keys {
					for (_, entry) in e.iter_mut() {
						if let TVal::Map(t) = entry {
							let before = t.len();
							t.retain(|(_, k)| k.get("pin").str() != pin_id || !matches!(k.get("pin"), TVal::Str(_)));
							taken += (before - t.len()) as f64;
						}
					}
					e.retain(|(_, entry)| !js::map_entries(entry).is_empty());
				}
				taken
			}
			fn range_pin_target_world(&self, _p: &TVal, _f: f64, _m: Option<ObjectMatrix>) -> V3 { unimplemented!() }
			fn capture_range_pin_target(&self, _c: &TVal, _t: &str, _f: f64, _a: &mut dyn FnMut(f64), _s: &str, _o: Option<&str>, _m: Option<ObjectMatrix>) -> PResult<TVal> { unimplemented!() }
			fn apply_range_pin(&self, _r: &TVal, _s: &mut TVal, _p: &TVal, _m: ObjectMatrix, _a: &mut dyn FnMut(f64), _l: &mut dyn FnMut(f64)) -> PResult<TVal> { unimplemented!() }
			fn range_pin_object_matrix_at(&self, _o: &TVal, _f: f64, _c: f64, _p: f64) -> M4 { unimplemented!() }
			fn ik_key_json(&self, _e: &TVal) -> TVal { unimplemented!() }
			fn ik_track_key_from_json(&self, _k: &TVal) -> TVal { unimplemented!() }
			fn placement_rows(&self, _k: &TVal) -> TVal { TVal::Arr(vec![]) }
			fn placement_track_key(&self, _p: &TVal) -> TVal { unimplemented!() }
			fn default_pose(&self) -> TVal { unimplemented!() }
			fn pose_bone_ids(&self) -> Vec<String> { unimplemented!() }
			fn restore_bind_positions(&self, _r: &TVal) {}
			fn apply_pose(&self, _r: &TVal, _b: &TVal) {}
			fn apply_hips_offset(&self, _r: &TVal, _y: f64) {}
			fn rest_fingers(&self, _j: &TVal) {}
			fn fingers_of(&self, _j: &TVal) -> TVal { unimplemented!() }
			fn solve_finger_gesture(&self, _f: &TVal, _t: &TVal, _x: &mut dyn FnMut(&str)) -> TVal { unimplemented!() }
			fn choose_ik_entry_pose(&self, _a: &TVal) -> TVal { unimplemented!() }
		}
	}
}
