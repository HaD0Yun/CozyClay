//! From declarations to records (CONTRACT.md 6.3): what bin/agent/box-script-tools.mjs `apply` does through the
//! Studio's actions on the base, written straight into the document. Order: deletes; things; people; shots in
//! start order; shots framed from subjects again. A name declared again with the same value writes nothing.
//! Errors carry the line of the name's statement; the caller's transaction drops every change on an error.

use std::rc::Rc;

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::model::{self, CharacterRecord, Document, Posture, KERNEL_BLOCK_KEY};
use cc_doc::probe::{Aabb, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

use crate::run::{run_script, Run};
use crate::value::{rec_to_value, var_to_value_with, Cam, Person, Rec, Shot, Thing};
use crate::{declarations_of, script_error, state_of, EvalOptions, EvalOutcome, Query};

/// The id collections and their counter keys (CONTRACT.md 5).
pub const COLLECTIONS: [&str; 5] = ["sculpt", "character", "waypoint", "shot", "camera-key"];
const SCULPT_DEFAULT_COLOR: &str = "#c2c6c8";
const OBJECT_LIMIT: f64 = 240.0;
const ROOT_ROOM_LIMIT: f64 = 11.0;
const MAX_WAYPOINTS: usize = 32;
const MAX_PARTS: usize = 48;
const FPS: f64 = 24.0;
const DEG: f64 = math::PI / 180.0;
/// The Studio's default lens of a new shot camera, degrees vertical (src/stage-startup-defaults.js).
const DEFAULT_FOV_DEG: f64 = 45.0;
const FRAMING_EPS: f64 = 1e-8;

fn fail(line: u32, name: &str, message: impl Into<String>) -> KernelError {
	KernelError::new(ErrorCode::Script, format!("{name}: {}", message.into())).at_line(line)
}

/// A refusal while the records are written: the script's (SCRIPT), or the measurement's own code when it could
/// not answer (NOT_BUILT): a measurement that is not built is never told as a mistake of the script (rule 7).
struct Fail {
	code: ErrorCode,
	message: String,
}
impl From<String> for Fail {
	fn from(message: String) -> Fail {
		Fail { code: ErrorCode::Script, message }
	}
}
impl From<&str> for Fail {
	fn from(message: &str) -> Fail {
		Fail { code: ErrorCode::Script, message: message.to_string() }
	}
}
fn measured(e: KernelError) -> Fail {
	Fail { code: if e.code == ErrorCode::NotBuilt { ErrorCode::NotBuilt } else { ErrorCode::Script }, message: e.message }
}
fn fail_with(line: u32, name: &str, f: Fail) -> KernelError {
	KernelError::new(f.code, format!("{name}: {}", f.message)).at_line(line)
}

/// `Math.round(v * 100) / 100`.
pub fn round2(v: f64) -> f64 {
	math::round_to(v, 2)
}
fn round3(v: f64) -> f64 {
	math::round_to(v, 3)
}
/// src/sculpt-recipe-read.js tidy: to 1e-4, and -0 as 0.
fn tidy(v: f64) -> f64 {
	let r = math::round(v * 1e4) / 1e4;
	if r == 0.0 {
		0.0
	} else {
		r
	}
}
/// src/scene-objects.js wrapAngle: into [-180, 180), 180 stored as -180.
pub fn wrap_angle(deg: f64) -> f64 {
	((((deg - -180.0) % 360.0) + 360.0) % 360.0) + -180.0
}
/// src/sculpt-recipe.js wrapDegrees: into (-180, 180].
fn wrap_degrees(deg: f64) -> f64 {
	let wrapped = ((((deg + 180.0) % 360.0) + 360.0) % 360.0) - 180.0;
	if wrapped == -180.0 {
		180.0
	} else {
		wrapped
	}
}
/// JS `Number.prototype.toFixed(1)`: a tie goes to the larger number.
fn to_fixed1(x: f64) -> String {
	let quarter = x * 4.0;
	if quarter == math::floor(quarter) && (x * 2.0) != math::floor(x * 2.0) && x.abs() < 1e15 {
		let up = if x >= 0.0 { math::ceil(x * 10.0) } else { -math::ceil(-x * 10.0) };
		return format!("{:.1}", up / 10.0);
	}
	format!("{:.1}", x)
}

fn n(v: f64) -> Value {
	Value::Num(v)
}
fn s(t: &str) -> Value {
	Value::str(t)
}

/// The kernel block's working form while an eval writes.
struct Block {
	counters: Vec<(String, u64)>,
	/// (name, kind, id, edited)
	ids: Vec<(String, String, String, bool)>,
}

impl Block {
	fn next_id(&mut self, collection: &str) -> String {
		let slot = match self.counters.iter_mut().find(|(c, _)| c == collection) {
			Some(slot) => slot,
			None => {
				self.counters.push((collection.to_string(), 0));
				self.counters.last_mut().expect("just pushed")
			}
		};
		slot.1 += 1;
		format!("{collection}-k{}", slot.1)
	}
	fn id_of(&self, name: &str) -> Option<String> {
		self.ids.iter().find(|(n, _, _, _)| n == name).map(|(_, _, id, _)| id.clone())
	}
	fn bind(&mut self, name: &str, kind: &str, id: &str) {
		self.ids.retain(|(n, _, _, _)| n != name);
		self.ids.push((name.to_string(), kind.to_string(), id.to_string(), false));
	}
	fn unbind(&mut self, name: &str) {
		self.ids.retain(|(n, _, _, _)| n != name);
	}
}

/// The highest `-k<n>` number among the ids of a scene's records, per collection, so counters never give an id
/// a record already has (a document without the kernel block, or with records a page added).
fn highest_ids(doc: &Document) -> Vec<(String, u64)> {
	let mut out: Vec<(String, u64)> = COLLECTIONS.iter().map(|c| (c.to_string(), 0)).collect();
	let mut see = |id: &str| {
		for (c, n) in out.iter_mut() {
			if let Some(rest) = id.strip_prefix(&format!("{c}-k")) {
				if let Ok(k) = rest.parse::<u64>() {
					*n = (*n).max(k);
				}
			}
		}
	};
	if let Some(scene) = doc.scene() {
		for o in scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]) {
			if let Some(id) = o.get("id").and_then(Value::as_str) {
				see(id);
			}
		}
		for c in scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]) {
			if let Some(id) = c.get("id").and_then(Value::as_str) {
				see(id);
			}
			for w in c.path(&["layer", "waypoints"]).and_then(Value::as_arr).unwrap_or(&[]) {
				if let Some(id) = w.get("id").and_then(Value::as_str) {
					see(id);
				}
			}
		}
		for shot in scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).unwrap_or(&[]) {
			if let Some(id) = shot.get("id").and_then(Value::as_str) {
				see(id);
			}
			for k in shot.get("cameraKeys").and_then(Value::as_arr).unwrap_or(&[]) {
				if let Some(id) = k.get("id").and_then(Value::as_str) {
					see(id);
				}
			}
		}
	}
	out
}

fn read_block(doc: &Document) -> Block {
	let stored = doc.kernel_block();
	let highest = highest_ids(doc);
	let counters = COLLECTIONS
		.iter()
		.map(|c| {
			let kept = stored.counters.iter().find(|(k, _)| k == c).map(|(_, n)| *n).unwrap_or(0);
			let seen = highest.iter().find(|(k, _)| k == c).map(|(_, n)| *n).unwrap_or(0);
			(c.to_string(), kept.max(seen))
		})
		.collect();
	let edited: Vec<String> = doc
		.scene()
		.and_then(|s| s.path(&["stage", KERNEL_BLOCK_KEY, "names"]))
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter(|row| row.get("edited").and_then(Value::as_bool) == Some(true))
		.filter_map(|row| row.get("name").and_then(Value::as_str).map(str::to_string))
		.collect();
	Block { counters, ids: stored.names.into_iter().map(|b| (b.name.clone(), b.kind, b.id, edited.contains(&b.name))).collect() }
}

// ---------- the active scene's lists ----------

fn scene_mut(doc: &mut Document) -> KernelResult<&mut Value> {
	doc.scene_mut().ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "the document has no scene"))
}
fn objects_mut(doc: &mut Document) -> KernelResult<&mut Vec<Value>> {
	scene_mut(doc)?.get_mut("objects").and_then(Value::as_arr_mut).ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "the scene has no objects list"))
}
fn stage_mut(doc: &mut Document) -> KernelResult<&mut Value> {
	let scene = scene_mut(doc)?;
	if scene.get("stage").and_then(Value::as_obj).is_none() {
		scene.set("stage", Value::obj::<&str>(vec![]));
	}
	scene.get_mut("stage").ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "the scene has no stage"))
}
fn characters_mut(doc: &mut Document) -> KernelResult<&mut Vec<Value>> {
	let stage = stage_mut(doc)?;
	if stage.get("characters").and_then(Value::as_arr).is_none() {
		stage.set("characters", Value::Arr(vec![]));
	}
	stage.get_mut("characters").and_then(Value::as_arr_mut).ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "the stage has no characters list"))
}
/// The shot document, made with an explicit length the first time a shot is added.
fn shot_document_mut(doc: &mut Document) -> KernelResult<&mut Value> {
	let frames = doc.frame_count();
	let scene = scene_mut(doc)?;
	if scene.get("shotDocument").map(Value::is_null).unwrap_or(true) {
		scene.set("shotDocument", Value::obj(vec![("version", n(model::SHOT_DOCUMENT_VERSION)), ("frameCount", n(frames as f64)), ("waypoints", Value::Arr(vec![])), ("shots", Value::Arr(vec![]))]));
	}
	let sd = scene.get_mut("shotDocument").ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "no shot document"))?;
	if sd.get("shots").and_then(Value::as_arr).is_none() {
		sd.set("shots", Value::Arr(vec![]));
	}
	Ok(sd)
}
fn shots_mut(doc: &mut Document) -> KernelResult<&mut Vec<Value>> {
	shot_document_mut(doc)?.get_mut("shots").and_then(Value::as_arr_mut).ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "no shots list"))
}
fn id_list(doc: &Document, path: &[&str]) -> Vec<String> {
	doc.scene().and_then(|s| s.path(path)).and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|r| r.get("id").and_then(Value::as_str).map(str::to_string)).collect()
}
fn collection_ids(doc: &Document, kind: &str) -> Vec<String> {
	match kind {
		"thing" => id_list(doc, &["objects"]),
		"person" => id_list(doc, &["stage", "characters"]),
		_ => id_list(doc, &["shotDocument", "shots"]),
	}
}
fn remove_record(doc: &mut Document, kind: &str, id: &str) -> KernelResult<()> {
	let list = match kind {
		"thing" => objects_mut(doc)?,
		"person" => characters_mut(doc)?,
		_ => {
			if doc.scene().and_then(|s| s.path(&["shotDocument", "shots"])).is_none() {
				return Ok(());
			}
			shots_mut(doc)?
		}
	};
	list.retain(|r| r.get("id").and_then(Value::as_str) != Some(id));
	Ok(())
}

// ---------- things ----------

/// box-script.mjs thingRecipe, then src/sculpt-recipe.js normalizeSculptRecipe for plain boxes: the parts as the
/// record stores them, or the Studio's refusal.
fn thing_parts(t: &Thing) -> Result<Vec<Value>, String> {
	if t.blocks.len() > MAX_PARTS {
		return Err(format!("Recipe refused at recipe.parts: expands to {} parts with mirrors; the limit is {MAX_PARTS}", t.blocks.len()));
	}
	let mut parts = Vec::new();
	for (i, k) in t.blocks.iter().enumerate() {
		let id = format!("b{}", i + 1);
		let size = [round3(k.w), round3(k.h), round3(k.d)];
		let position = [round3(k.x), round3(k.y + k.h / 2.0), round3(k.z)];
		for (axis, v) in size.iter().enumerate() {
			if !(0.001..=240.0).contains(v) {
				return Err(format!("Recipe refused at parts[{id}].size[{axis}]: extent must be 0.001-240 m, got {}", fmt_number(*v)));
			}
		}
		for (axis, v) in position.iter().enumerate() {
			if v.abs() > 240.0 {
				return Err(format!("Recipe refused at parts[{id}].position[{axis}]: must be within ±240 m, got {}", fmt_number(*v)));
			}
		}
		let turn = if k.turn != 0.0 && !k.turn.is_nan() { round3(k.turn) } else { 0.0 };
		let rotation = [0.0, turn, 0.0].map(|d| tidy(wrap_degrees(d)));
		parts.push(Value::obj(vec![
			("id", s(&id)),
			("shape", s("box")),
			("size", Value::Arr(size.iter().map(|v| n(tidy(*v))).collect())),
			("position", Value::Arr(position.iter().map(|v| n(tidy(*v))).collect())),
			("rotation", Value::Arr(rotation.iter().map(|v| n(*v)).collect())),
			("color", s(k.color.as_deref().unwrap_or(SCULPT_DEFAULT_COLOR))),
			("roundness", n(0.1)),
		]));
	}
	Ok(parts)
}

fn vec3(v: Option<&Value>) -> [f64; 3] {
	let a = v.and_then(Value::as_arr).unwrap_or(&[]);
	[0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.0))
}

/// src/sculpt-recipe.js sculptStandingBox over plain box parts: (footprint width, depth, height).
pub fn standing_box(parts: &[Value]) -> (f64, f64, f64) {
	let mut min = [f64::INFINITY; 3];
	let mut max = [f64::NEG_INFINITY; 3];
	for part in parts {
		let size = vec3(part.get("size"));
		let p = vec3(part.get("position"));
		let r = vec3(part.get("rotation")).map(|d| d * DEG);
		let (a, b, c, d, e, f) = (math::cos(r[0]), math::sin(r[0]), math::cos(r[1]), math::sin(r[1]), math::cos(r[2]), math::sin(r[2]));
		let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
		let col = [[c * e, af + be * d, bf - ae * d], [-c * f, ae - bf * d, be + af * d], [d, -b * c, a * c]];
		let half = size.map(|v| v / 2.0);
		for x in [-half[0], half[0]] {
			for y in [-half[1], half[1]] {
				for z in [-half[2], half[2]] {
					for axis in 0..3 {
						let w = col[0][axis] * x + col[1][axis] * y + col[2][axis] * z + p[axis];
						min[axis] = min[axis].min(w);
						max[axis] = max[axis].max(w);
					}
				}
			}
		}
	}
	let (min, max) = (min.map(tidy), max.map(tidy));
	let width = tidy(0.001f64.max(2.0 * min[0].abs().max(max[0].abs())));
	let depth = tidy(0.001f64.max(2.0 * min[2].abs().max(max[2].abs())));
	(width, depth, tidy(0.05f64.max(max[1])))
}

struct Notes<'a> {
	notes: &'a mut Vec<String>,
	strict: bool,
}

impl Notes<'_> {
	/// A value past the Studio's limit: clamped with a note, or refused under strict.
	fn clamp(&mut self, line: u32, name: &str, what: &str, v: f64, lo: f64, hi: f64) -> KernelResult<f64> {
		let c = v.max(lo).min(hi);
		if c != v {
			let text = format!("{what} {} is outside the Studio's limits {}..{}; stored as {}", fmt_number(v), fmt_number(lo), fmt_number(hi), fmt_number(c));
			if self.strict {
				return Err(fail(line, name, text));
			}
			self.notes.push(format!("{name}: {text}"));
		}
		Ok(c)
	}
}

fn write_thing(doc: &mut Document, block: &mut Block, name: &str, t: &Thing, line: u32, live: Option<String>, notes: &mut Notes) -> KernelResult<bool> {
	let parts = thing_parts(t).map_err(|m| fail(line, name, m))?;
	let (width, depth, height) = standing_box(&parts);
	let x = notes.clamp(line, name, "x", round2(t.at[0]), -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let y = notes.clamp(line, name, "y", round2(t.at[1]), 0.0, OBJECT_LIMIT)?;
	let z = notes.clamp(line, name, "z", round2(t.at[2]), -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let rot = wrap_angle(round2(t.turn));
	let recipe = Value::obj(vec![("version", n(1.0)), ("parts", Value::Arr(parts))]);
	let footprint = Value::obj(vec![("width", n(width)), ("depth", n(depth))]);
	let objects = objects_mut(doc)?;
	if let Some(id) = &live {
		if let Some(row) = objects.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id)) {
			for (k, v) in [("name", s(name)), ("x", n(x)), ("y", n(y)), ("z", n(z)), ("rot", n(rot)), ("recipe", recipe), ("footprint", footprint), ("height", n(height))] {
				row.set(k, v);
			}
			block.bind(name, "thing", id);
			return Ok(false);
		}
	}
	let id = block.next_id("sculpt");
	objects.push(Value::obj(vec![
		("id", s(&id)),
		("name", s(name)),
		("renderer", s("sculpt")),
		("x", n(x)),
		("y", n(y)),
		("z", n(z)),
		("rot", n(rot)),
		("rotX", n(0.0)),
		("rotZ", n(0.0)),
		("scaleX", n(1.0)),
		("scaleY", n(1.0)),
		("scaleZ", n(1.0)),
		("path", Value::Null),
		("color", s(SCULPT_DEFAULT_COLOR)),
		("parent", Value::Null),
		("attach", Value::Null),
		("hidden", Value::Bool(false)),
		("recipe", recipe),
		("footprint", footprint),
		("height", n(height)),
	]));
	block.bind(name, "thing", &id);
	Ok(true)
}

// ---------- people ----------

fn character_view(doc: &Document, id: &str) -> Option<CharacterRecord> {
	doc.characters().into_iter().find(|c| c.id == id)
}

/// src/motion/waypoints.js judgeNextWaypoint with slowLegs (a box person may step slower than a walk).
fn judge(last: (f64, f64, f64), next: (f64, f64, f64)) -> Result<(), String> {
	let gap = next.0 - last.0;
	if gap < 8.0 {
		return Err(format!("Pins need at least 8 frames (0.3 s) between them — scrub past frame {}", fmt_number(last.0 + 8.0)));
	}
	let dist = math::hypot(next.1 - last.1, next.2 - last.2);
	if dist <= 0.05 {
		return Ok(());
	}
	let speed = dist / (gap / FPS);
	if speed > 3.0 {
		let needed = math::ceil((dist / 3.0) * FPS);
		return Err(format!("{} m/s is faster than anyone moves (max 3) — pin at frame {} or later, or click closer", to_fixed1(speed), fmt_number(last.0 + needed)));
	}
	Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_person(doc: &mut Document, block: &mut Block, probe: &dyn SceneProbe, name: &str, p: &Person, line: u32, id: Option<String>, notes: &mut Notes) -> KernelResult<bool> {
	let posture = Posture::parse(&p.posture).unwrap_or(Posture::Stand);
	let x = notes.clamp(line, name, "x", p.at[0], -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let z = notes.clamp(line, name, "z", p.at[1], -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let rot = wrap_angle(p.face);
	let scale = p.scale.unwrap_or(1.0);
	let y = match posture {
		Posture::Stand => 0.0,
		_ => probe.rest_height(doc, posture, x, z, rot, scale).map_err(|e| fail_with(line, name, measured(e)))?.y,
	};
	let tint = p.color.clone().map(Value::Str).unwrap_or(Value::Null);
	let fresh = id.is_none();
	let id = match id {
		Some(id) => {
			let rows = characters_mut(doc)?;
			let row = rows.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(&id)).ok_or_else(|| fail(line, name, format!("no character {id} in the scene")))?;
			for (k, v) in [("posture", s(posture.as_str())), ("x", n(x)), ("y", n(y)), ("z", n(z)), ("rot", n(rot)), ("tint", tint), ("scale", n(scale))] {
				row.set(k, v);
			}
			let mut layer = row.get("layer").cloned().filter(|l| l.as_obj().is_some()).unwrap_or_else(|| Value::obj::<&str>(vec![]));
			layer.set("waypoints", Value::Arr(vec![]));
			row.set("layer", layer);
			id
		}
		None => {
			let id = block.next_id("character");
			characters_mut(doc)?.push(Value::obj(vec![
				("id", s(&id)),
				("model", s(model::BOX_PERSON_MODEL)),
				("posture", s(posture.as_str())),
				("x", n(x)),
				("y", n(y)),
				("z", n(z)),
				("rot", n(rot)),
				("hidden", Value::Bool(false)),
				("parent", Value::Null),
				("tint", tint),
				("pose", Value::Null),
				("identityImage", Value::Null),
				("scale", n(scale)),
				("subject", s("")),
				("layer", Value::obj(vec![("waypoints", Value::Arr(vec![]))])),
				("ikEdits", Value::Null),
				("motionTake", Value::Null),
			]));
			id
		}
	};
	block.bind(name, "person", &id);
	// the pins, as src/domains/cast.js addCharacterWaypoint writes each in turn
	let last_frame = doc.frame_count() as f64 - 1.0;
	let mut written: Vec<(f64, f64, f64, Option<f64>, Option<Posture>)> = Vec::new(); // frame, x, z, heading, posture
	let mut rows: Vec<Value> = Vec::new();
	for pin in &p.pins {
		if pin.frame < 1.0 || pin.frame > last_frame {
			return Err(fail(line, name, format!("Frame {} is outside the root path's frames 1-{}.", fmt_number(pin.frame), fmt_number(last_frame))));
		}
		if rows.len() + 1 > MAX_WAYPOINTS {
			return Err(fail(line, name, format!("The root path is capped at {MAX_WAYPOINTS} waypoints; remove one first.")));
		}
		let px = notes.clamp(line, name, &format!("pin {} x", fmt_number(pin.frame)), pin.x, -ROOT_ROOM_LIMIT, ROOT_ROOM_LIMIT)?;
		let pz = notes.clamp(line, name, &format!("pin {} z", fmt_number(pin.frame)), pin.z, -ROOT_ROOM_LIMIT, ROOT_ROOM_LIMIT)?;
		let held = pin.posture.as_deref().and_then(Posture::parse);
		let y = match pin.y {
			Some(h) => round2(h),
			None => {
				// src/box-person-path.js pinRest: the posture that holds here, facing the way it has here
				let now = held.or_else(|| written.iter().rev().find_map(|w| w.4)).unwrap_or(posture);
				let turn = |from: (f64, f64, f64), to: (f64, f64)| -> f64 {
					if to.0 != from.0 || to.1 != from.1 {
						(math::atan2(to.0 - from.0, to.1 - from.1) * 180.0) / math::PI
					} else {
						from.2
					}
				};
				let mut prev = (x, z, rot);
				for w in &written {
					let heading = w.3.unwrap_or_else(|| turn(prev, (w.1, w.2)));
					prev = (w.1, w.2, heading);
				}
				let faces = pin.face.unwrap_or_else(|| turn(prev, (px, pz)));
				let character = character_view(doc, &id).ok_or_else(|| fail(line, name, "the person's row is gone"))?;
				probe.rest_height(doc, now, px, pz, faces, character.scale).map_err(|e| fail_with(line, name, measured(e)))?.y
			}
		};
		let previous = written.last().map(|w| (w.0, w.1, w.2)).unwrap_or((0.0, x, z));
		judge(previous, (pin.frame, px, pz)).map_err(|m| fail(line, name, format!("Not placed — {m}")))?;
		let mut fields = vec![("id", s(&block.next_id("waypoint"))), ("frame", n(pin.frame)), ("x", n(px)), ("z", n(pz)), ("heading", pin.face.map(n).unwrap_or(Value::Null))];
		if let Some(h) = held {
			fields.push(("posture", s(h.as_str())));
		}
		fields.push(("y", n(y)));
		rows.push(Value::obj(fields));
		written.push((pin.frame, px, pz, pin.face, held));
		set_waypoints(doc, &id, rows.clone())?;
	}
	Ok(fresh)
}

fn set_waypoints(doc: &mut Document, id: &str, rows: Vec<Value>) -> KernelResult<()> {
	let chars = characters_mut(doc)?;
	if let Some(row) = chars.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id)) {
		let mut layer = row.get("layer").cloned().filter(|l| l.as_obj().is_some()).unwrap_or_else(|| Value::obj::<&str>(vec![]));
		layer.set("waypoints", Value::Arr(rows));
		row.set("layer", layer);
	}
	Ok(())
}

// ---------- shots ----------

fn camera_block() -> Value {
	Value::obj(vec![
		("mode", s("keys")),
		(
			"followCam",
			Value::obj(vec![("distance", n(3.0)), ("height", n(1.6)), ("response", n(0.7)), ("lead", n(0.25)), ("railStartMode", s("head")), ("pitchOffsetDeg", n(0.0)), ("orbitOffsetDeg", n(0.0))]),
		),
		("cameraRail", Value::Null),
		("railFollow", Value::Null),
		("craneHeight", Value::Null),
		("dollyTiming", Value::Null),
	])
}

const FRAMING_FRACTIONS: [(&str, f64); 7] = [("extreme close-up", 3.4), ("close-up", 2.2), ("medium close-up", 1.375), ("medium shot", 0.975), ("medium-wide shot", 0.66), ("wide shot", 0.41), ("extreme wide shot", 0.2)];
const FRAMING_LEVELS: [(&str, f64); 6] = [("ground", 0.3 / 1.8), ("low", 0.7 / 1.8), ("hip", 1.1 / 1.8), ("eye", 1.65 / 1.8), ("high", 2.1 / 1.8), ("overhead", 2.8 / 1.8)];
const FRAMING_ANGLES: [(&str, f64); 5] = [("front", 0.0), ("front three-quarter", 40.0), ("profile", 90.0), ("rear three-quarter", 140.0), ("back", 180.0)];
fn table(t: &[(&str, f64)], key: &str) -> f64 {
	t.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or(0.0)
}

/// A framing (`{ pos, yaw, pitch, fovDeg }`) of a camera at `eye` looking at `look` through `focal` mm: the end of
/// src/studio-agent-commands.js frameDraft. `held_yaw`: the yaw a straight up or down sight line keeps.
fn framing_of(doc: &Document, eye: [f64; 3], look: [f64; 3], focal: f64, held_yaw: f64) -> Result<Value, String> {
	let filmback = doc.filmback();
	let fov = 2.0 * math::atan(filmback.used_height_mm() / (2.0 * focal));
	let fov_deg = fov / DEG;
	if !(14.0..=90.0).contains(&fov_deg) {
		return Err("Requested lens is outside the editor FOV range.".into());
	}
	let d = [look[0] - eye[0], look[1] - eye[1], look[2] - eye[2]];
	if math::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) <= FRAMING_EPS {
		return Err("Camera position and aim must differ.".into());
	}
	let level = math::hypot(d[0], d[2]);
	let yaw = if level < 1e-10 { held_yaw } else { math::atan2(-d[0], -d[2]) };
	let pitch = math::atan2(d[1], level);
	Ok(Value::obj(vec![("pos", Value::obj(vec![("x", n(eye[0])), ("y", n(eye[1])), ("z", n(eye[2]))])), ("yaw", n(yaw)), ("pitch", n(pitch)), ("fovDeg", n(fov_deg))]))
}

/// The camera an intent asks for, framed on the subjects' boxes at `frame` (src/studio-agent-commands.js
/// frameDraft over FRAMING_FRACTIONS, FRAMING_LEVELS, FRAMING_ANGLES).
fn intent_camera(doc: &Document, probe: &dyn SceneProbe, subjects: &[CharacterRecord], intent: &crate::value::Intent, frame: f64) -> Result<([f64; 3], [f64; 3], f64), Fail> {
	let filmback = doc.filmback();
	let mut b: Option<Aabb> = None;
	for c in subjects {
		let one = probe.figure_bounds(doc, c, frame).map_err(measured)?;
		b = Some(match b {
			None => one,
			Some(a) => Aabb { min: [0, 1, 2].map(|i| a.min[i].min(one.min[i])), max: [0, 1, 2].map(|i| a.max[i].max(one.max[i])) },
		});
	}
	let b = b.ok_or("a shot needs at least one person in the scene to frame")?;
	let height = b.max[1] - b.min[1];
	if height <= FRAMING_EPS {
		return Err(Fail::from(format!("{} has no measurable height yet (its body is still loading); wait a moment and send the same frame_shot again.", subjects[0].id)));
	}
	let focal = intent.focal_mm.unwrap_or_else(|| filmback.used_height_mm() / (2.0 * math::tan((DEFAULT_FOV_DEG * DEG) / 2.0)));
	let fov = 2.0 * math::atan(filmback.used_height_mm() / (2.0 * focal));
	if fov / DEG < 14.0 || fov / DEG > 90.0 {
		return Err("Requested lens is outside the editor FOV range.".into());
	}
	let look = [(b.min[0] + b.max[0]) / 2.0, b.min[1] + height * (1.3 / 1.8), (b.min[2] + b.max[2]) / 2.0];
	let width = if subjects.len() > 1 { math::hypot(b.max[0] - b.min[0], b.max[2] - b.min[2]) } else { 0.0 };
	let distance = height.max(width / filmback.aspect) / (2.0 * table(&FRAMING_FRACTIONS, &intent.size) * math::tan(fov / 2.0));
	let y = b.min[1] + height * table(&FRAMING_LEVELS, intent.level.as_deref().unwrap_or("eye"));
	let dy = y - look[1];
	if distance * distance <= dy * dy + FRAMING_EPS {
		return Err("The exact lens cannot satisfy both requested size and level.".into());
	}
	let horizontal = math::sqrt(distance * distance - dy * dy);
	let sign = if intent.side.as_deref() == Some("right") { -1.0 } else { 1.0 };
	let angle = (subjects[0].rot + sign * table(&FRAMING_ANGLES, intent.view.as_deref().unwrap_or("front"))) * DEG;
	Ok(([look[0] + math::sin(angle) * horizontal, y, look[2] + math::cos(angle) * horizontal], look, focal))
}

/// Put the key at `frame` on shot `id` (replacing one at that frame, which keeps its id) and the subjects.
#[allow(clippy::too_many_arguments)]
fn frame_shot(doc: &mut Document, block: &mut Block, probe: &dyn SceneProbe, id: &str, subject_ids: &[String], frame: f64, cam: Option<&Cam>, intent: Option<&crate::value::Intent>) -> Result<(), Fail> {
	let shot = doc.shots().into_iter().find(|s| s.id == id).ok_or("the shot is gone")?;
	let held_yaw = shot.camera_keys.first().map(|k| k.framing.yaw).unwrap_or(0.0);
	let mut subjects = Vec::new();
	for sid in subject_ids {
		let c = character_view(doc, sid).ok_or_else(|| format!("no character {sid} in this scene"))?;
		if c.hidden {
			return Err(format!("{sid} is hidden, so it cannot be framed").into());
		}
		subjects.push(c);
	}
	let framing = match (cam, intent) {
		(Some(c), _) => framing_of(doc, c.position, c.look_at, c.focal_mm, held_yaw)?,
		(None, Some(i)) => {
			let (eye, look, focal) = intent_camera(doc, probe, &subjects, i, frame)?;
			framing_of(doc, eye, look, focal, held_yaw)?
		}
		_ => return Err(Fail::from("a shot needs eye= and look= or size=")),
	};
	let key_id = shot.camera_keys.iter().find(|k| k.frame == frame).map(|k| k.id.clone()).unwrap_or_else(|| block.next_id("camera-key"));
	let shots = shots_mut(doc).map_err(|e| e.message)?;
	let row = shots.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id)).ok_or("the shot is gone")?;
	let mut keys: Vec<Value> = row.get("cameraKeys").and_then(Value::as_arr).unwrap_or(&[]).iter().filter(|k| k.get("frame").and_then(Value::as_f64) != Some(frame)).cloned().collect();
	keys.push(Value::obj(vec![("id", s(&key_id)), ("frame", n(frame)), ("framing", framing)]));
	keys.sort_by(|a, b| {
		let (fa, fb) = (a.get("frame").and_then(Value::as_f64).unwrap_or(0.0), b.get("frame").and_then(Value::as_f64).unwrap_or(0.0));
		fa.partial_cmp(&fb).unwrap_or(std::cmp::Ordering::Equal)
	});
	row.set("cameraKeys", Value::Arr(keys));
	row.set("subjectIds", Value::Arr(subject_ids.iter().map(|x| s(x)).collect()));
	if let Some(camera) = row.get_mut("camera") {
		camera.set("mode", s("keys"));
	}
	Ok(())
}

/// The person ids a shot frames; a thing among its subjects is left out with a note (box-script-tools.mjs subjectsOf).
fn subjects_of(run: &Run, block: &Block, shot: &Shot, notes: Option<&mut Vec<String>>) -> Result<Vec<String>, String> {
	let kind = |n: &str| run.decls.get(n).map(|d| d.value.kind());
	if let (Some(list), Some(notes)) = (&shot.subjects, notes) {
		let things: Vec<&str> = list.iter().filter(|n| kind(n) == Some("thing")).map(String::as_str).collect();
		if !things.is_empty() {
			notes.push(format!("a shot frames people only: {} left out of its subjects", things.join(", ")));
		}
	}
	let names: Vec<String> = match &shot.subjects {
		Some(list) => list.clone(),
		None => run.decls.items.iter().filter(|(_, d)| d.value.kind() == "person").map(|(n, _)| n.clone()).collect(),
	};
	let ids: Vec<String> = names.iter().filter(|n| kind(n) == Some("person")).filter_map(|n| block.id_of(n)).collect();
	if ids.is_empty() {
		return Err("a shot needs at least one person in the scene to frame".into());
	}
	Ok(ids)
}

#[allow(clippy::too_many_arguments)]
fn write_shot(doc: &mut Document, block: &mut Block, probe: &dyn SceneProbe, run: &Run, name: &str, shot: &Shot, line: u32, notes: &mut Vec<String>) -> KernelResult<()> {
	if let Some(over) = &shot.over {
		return Err(fail(line, name, format!("over={over} is not built for box people yet: write the shot without over= (a camera held from its start), or place a fixed camera with eye=, look= and key()")));
	}
	let subject_ids = subjects_of(run, block, shot, Some(notes)).map_err(|m| fail(line, name, m))?;
	let frames = doc.frame_count() as f64;
	let start = shot.start;
	let end = shot.end.min(frames) - 1.0;
	if start > end {
		return Err(fail(line, name, format!("a shot from frame {} starts past the timeline's last frame {}", fmt_number(start), fmt_number(frames - 1.0))));
	}
	for other in doc.shots() {
		if other.start_frame <= end && start <= other.end_frame {
			let who = block.ids.iter().find(|(_, _, id, _)| *id == other.id).map(|(n, _, _, _)| n.clone()).unwrap_or_else(|| other.id.clone());
			return Err(fail(line, name, format!("frames {}-{} meet shot {who} (frames {}-{}); shots may not overlap", fmt_number(start), fmt_number(end), fmt_number(other.start_frame), fmt_number(other.end_frame))));
		}
	}
	let id = block.next_id("shot");
	let record = Value::obj(vec![("id", s(&id)), ("name", s(name)), ("startFrame", n(start)), ("endFrame", n(end)), ("cameraKeys", Value::Arr(vec![])), ("camera", camera_block()), ("subjectIds", Value::Arr(vec![]))]);
	let shots = shots_mut(doc)?;
	let at = shots.iter().position(|r| r.get("startFrame").and_then(Value::as_f64).unwrap_or(0.0) > start).unwrap_or(shots.len());
	shots.insert(at, record);
	block.bind(name, "shot", &id);
	frame_shot(doc, block, probe, &id, &subject_ids, start, shot.exact.as_ref(), shot.intent.as_ref()).map_err(|m| fail_with(line, name, m))?;
	for k in &shot.keys {
		let frame = k.frame.unwrap_or(start);
		if frame > end {
			return Err(fail(line, name, format!("a key at frame {} lies past the shot's last frame {} on this timeline", fmt_number(frame), fmt_number(end))));
		}
		frame_shot(doc, block, probe, &id, &subject_ids, frame, Some(k), None).map_err(|m| fail_with(line, name, m))?;
	}
	Ok(())
}

// ---------- the eval ----------

pub fn eval(doc: &mut Document, source: &str, options: EvalOptions, probe: &dyn SceneProbe) -> KernelResult<EvalOutcome> {
	let before = declarations_of(doc);
	let state = state_of(&before);
	let run = run_script(source, &state).map_err(script_error)?;
	let mut block = read_block(doc);
	let mut out = EvalOutcome::default();
	let prev_kind = |name: &str| state.decls.get(name).map(|d| d.value.kind());
	let line_of = |name: &str| run.decls.get(name).map(|d| d.line).unwrap_or(0);

	// a bound record the user removed meanwhile is made again
	let live = |doc: &Document, block: &Block, name: &str, kind: &str| -> Option<String> { block.id_of(name).filter(|id| collection_ids(doc, kind).contains(id)) };

	// deletions, and names whose kind changed
	let mut person_gone = false;
	for name in &run.deletes {
		if let Some(kind) = prev_kind(name) {
			if let Some(id) = live(doc, &block, name, kind) {
				remove_record(doc, kind, &id)?;
			}
			person_gone |= kind == "person";
			out.removed.push(name.clone());
		}
		block.unbind(name);
	}
	for name in &run.touched {
		if let (Some(was), Some(now)) = (prev_kind(name), run.decls.get(name).map(|d| d.value.kind())) {
			if was != now {
				if let Some(id) = live(doc, &block, name, was) {
					remove_record(doc, was, &id)?;
				}
				person_gone |= was == "person";
				block.unbind(name);
			}
		}
	}
	let touched: Vec<String> = run.touched.iter().filter(|n| run.decls.has(n)).cloned().collect();
	let of = |kind: &str| touched.iter().filter(|n| run.decls.get(n).map(|d| d.value.kind()) == Some(kind)).cloned().collect::<Vec<_>>();
	let changed = |doc: &Document, block: &Block, name: &str| -> bool {
		let now = run.decls.get(name).map(|d| d.value.clone());
		let was = state.decls.get(name).map(|d| d.value.clone());
		match (was, now) {
			(Some(was), Some(now)) => {
				let kind = now.kind();
				!(live(doc, block, name, kind).is_some() && rec_to_value(&was).to_json() == rec_to_value(&now).to_json())
			}
			_ => true,
		}
	};
	let mut notes = std::mem::take(&mut out.notes);
	let mut people_moved = false;
	{
		let mut clamp = Notes { notes: &mut notes, strict: options.strict };
		// things first: a person's rest and a shot's framing read the set
		let mut things_changed = false;
		for name in of("thing") {
			if !changed(doc, &block, &name) {
				out.same.push(name);
				continue;
			}
			things_changed = true;
			let decl = run.decls.get(&name).map(|d| d.value.clone());
			let Some(Rec::Thing(t)) = decl.as_deref().cloned() else { continue };
			let id = live(doc, &block, &name, "thing");
			let fresh = write_thing(doc, &mut block, &name, &t, line_of(&name), id, &mut clamp)?;
			if fresh {
				out.added.push(name);
			} else {
				out.changed.push(name);
			}
		}
		for name in of("person") {
			if !changed(doc, &block, &name) {
				out.same.push(name);
				continue;
			}
			people_moved = true;
			let decl = run.decls.get(&name).map(|d| d.value.clone());
			let Some(Rec::Person(p)) = decl.as_deref().cloned() else { continue };
			let mut id = live(doc, &block, &name, "person");
			let mut fresh = id.is_none();
			if id.is_none() {
				// the first person a script declares takes a box person of the stage that no name binds
				let bound: Vec<String> = block.ids.iter().map(|(_, _, id, _)| id.clone()).collect();
				if let Some(free) = doc.characters().into_iter().find(|c| c.is_box_person() && !bound.contains(&c.id)) {
					id = Some(free.id);
					fresh = true;
				}
			}
			write_person(doc, &mut block, probe, &name, &p, line_of(&name), id, &mut clamp)?;
			if fresh {
				out.added.push(name);
			} else {
				out.changed.push(name);
			}
		}
		if things_changed {
			people_moved = true;
		}
	}
	// shots: a changed one is made again (its old camera keys go with it), in start order; one framed from its people
	// is framed again when they or the set changed (it keeps its framing intent)
	let shots = of("shot");
	let redo: Vec<String> = shots.iter().filter(|n| changed(doc, &block, n)).cloned().collect();
	for name in &redo {
		if let Some(id) = live(doc, &block, name, "shot") {
			remove_record(doc, "shot", &id)?;
		}
		block.unbind(name);
	}
	let mut order: Vec<(f64, String)> = redo.iter().map(|n| (run.decls.get(n).and_then(|d| if let Rec::Shot(s) = &*d.value { Some(s.start) } else { None }).unwrap_or(0.0), n.clone())).collect();
	order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
	for (_, name) in &order {
		let decl = run.decls.get(name).map(|d| d.value.clone());
		let Some(Rec::Shot(shot)) = decl.as_deref().cloned() else { continue };
		write_shot(doc, &mut block, probe, &run, name, &shot, line_of(name), &mut notes)?;
		if state.decls.has(name) {
			out.changed.push(name.clone());
		} else {
			out.added.push(name.clone());
		}
	}
	// a person removed is a change of the people a shot is framed from, as one moved or added is. A shot left with
	// no person at all keeps its camera (there is nothing to frame it from); the eval that removed its last person
	// says so below. (The base framed again only for moved or added people, and failed the whole eval on a shot
	// left without people.)
	if people_moved || person_gone {
		for (name, d) in &run.decls.items {
			let Rec::Shot(shot) = &*d.value else { continue };
			if shot.intent.is_none() || redo.contains(name) {
				continue;
			}
			let Some(id) = live(doc, &block, name, "shot") else { continue };
			let line = line_of(name).max(state.decls.get(name).map(|d| d.line).unwrap_or(0));
			let Ok(subject_ids) = subjects_of(&run, &block, shot, None) else { continue };
			frame_shot(doc, &mut block, probe, &id, &subject_ids, shot.start, None, shot.intent.as_ref()).map_err(|m| fail_with(line, name, m))?;
			out.reframed.push(name.clone());
		}
	}
	for name in &shots {
		if !redo.contains(name) {
			out.same.push(name.clone());
		}
	}
	// a shot's record names the people its declaration names, in the declarations' order. When a person was made
	// again under a new id, joined or left a shot of everyone, or changed its place among the names, the shots'
	// records follow, so the record is what one eval of the whole script would write; the measurement reads the
	// record. A shot whose record a page edited keeps the page's subjects. A shot left with no person keeps its
	// record, and the eval that took its last person away says so.
	for (name, d) in &run.decls.items {
		let Rec::Shot(shot) = &*d.value else { continue };
		let Some(id) = live(doc, &block, name, "shot") else { continue };
		if block.ids.iter().any(|(n, _, _, edited)| n == name && *edited) && !run.touched.contains(name) {
			continue;
		}
		match subjects_of(&run, &block, shot, None) {
			Ok(ids) => {
				let held: Vec<String> = doc.shots().into_iter().find(|s| s.id == id).map(|s| s.subject_ids).unwrap_or_default();
				if held != ids {
					if let Some(row) = shots_mut(doc)?.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(&id)) {
						row.set("subjectIds", Value::Arr(ids.iter().map(|x| s(x)).collect()));
					}
				}
			}
			Err(_) if person_gone => notes.push(format!("{name}: no person to frame")),
			Err(_) => {}
		}
	}
	out.notes = notes;
	out.queries = run
		.queries
		.iter()
		.map(|q| match q {
			crate::run::RunQuery::Facts { names, line } => Query::Facts { names: names.clone(), line: *line },
			crate::run::RunQuery::Gap { text, line } => Query::Gap { text: text.clone(), line: *line },
		})
		.collect();
	write_block(doc, &block, &run)?;
	Ok(out)
}

/// Store the declarations, the ids they bind and the counters in `stage.kernel`.
fn write_block(doc: &mut Document, block: &Block, run: &Run) -> KernelResult<()> {
	let touched = &run.touched;
	let first_name = |r: &Rc<Rec>| run.decls.items.iter().find(|(_, d)| Rc::ptr_eq(&d.value, r)).map(|(n, _)| n.clone());
	let mut names = Vec::new();
	for (name, d) in &run.decls.items {
		let Some((_, kind, id, edited)) = block.ids.iter().find(|(n, _, _, _)| n == name) else { continue };
		let mut row = vec![("name", s(name)), ("kind", s(kind)), ("id", s(id)), ("source", s(&d.source)), ("value", rec_to_value(&d.value))];
		if let Some(first) = first_name(&d.value).filter(|f| f != name) {
			row.push(("sameAs", s(&first)));
		}
		if *edited && !touched.contains(name) {
			row.push(("edited", Value::Bool(true)));
		}
		names.push(Value::obj(row));
	}
	let vars = Value::Arr(run.vars.items.iter().map(|(n, v)| Value::obj(vec![("name", s(n)), ("value", var_to_value_with(v, &first_name))])).collect());
	let macros = Value::Arr(run.macros.items.iter().map(|(n, m)| Value::obj(vec![("name", s(n)), ("source", s(&m.source))])).collect());
	let counters = Value::Obj(block.counters.iter().map(|(c, k)| (c.clone(), n(*k as f64))).collect());
	let kernel = Value::obj(vec![("version", n(model::KERNEL_BLOCK_VERSION)), ("counters", counters), ("names", Value::Arr(names)), ("vars", vars), ("macros", macros)]);
	stage_mut(doc)?.set(KERNEL_BLOCK_KEY, kernel);
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn angles_wrap_as_the_studio_wraps_them() {
		assert_eq!(wrap_angle(180.0), -180.0);
		assert_eq!(wrap_angle(-180.0), -180.0);
		assert_eq!(wrap_angle(190.0), -170.0);
		assert_eq!(wrap_degrees(-180.0), 180.0);
		assert_eq!(to_fixed1(3.25), "3.3");
		assert_eq!(to_fixed1(3.14), "3.1");
	}
}
