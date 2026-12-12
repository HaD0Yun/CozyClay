//! From declarations to records (CONTRACT.md 6.3): what bin/agent/box-script-tools.mjs `apply` does through the
//! Studio's actions on the base, written straight into the document. Order: deletes; things; people; shots in
//! start order; shots framed from subjects again. A name declared again with the same value writes nothing.
//! Errors carry the line of the name's statement; the caller's transaction drops every change on an error.

use std::rc::Rc;

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::model::{self, CharacterRecord, Document, Form, Posture, KERNEL_BLOCK_KEY};
use cc_doc::probe::{Aabb, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

use crate::run::{run_script, Run};
use crate::value::{rec_to_value, var_to_value_with, Cam, Person, Rec, Shot, Thing};
use crate::{declarations_of, script_error, state_of, EvalOptions, EvalOutcome, Query};

/// The id collections and their counter keys (CONTRACT.md 5).
pub const COLLECTIONS: [&str; 5] = ["sculpt", "character", "waypoint", "shot", "camera-key"];
/// The counter of the motion asks of a human project (CONTRACT-HUMAN.md 4.1): `motion-k<n>`.
pub const ASK_COLLECTION: &str = "motion";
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
	/// The motion asks (`stage.kernel.asks`, CONTRACT-HUMAN.md 4.1), as stored.
	asks: Vec<Value>,
	/// The block held an `asks` list before this eval (it is written back even when empty then).
	had_asks: bool,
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

/// The asks of the active scene's kernel block, as stored; none when the block holds no `asks` list.
pub(crate) fn stored_asks(doc: &Document) -> Option<Vec<Value>> {
	doc.scene().and_then(|s| s.path(&["stage", KERNEL_BLOCK_KEY, "asks"])).and_then(Value::as_arr).map(|a| a.to_vec())
}

fn read_block(doc: &Document) -> Block {
	let stored = doc.kernel_block();
	let highest = highest_ids(doc);
	let asks = stored_asks(doc);
	let had_asks = asks.is_some();
	let asks = asks.unwrap_or_default();
	let mut counters: Vec<(String, u64)> = COLLECTIONS
		.iter()
		.map(|c| {
			let kept = stored.counters.iter().find(|(k, _)| k == c).map(|(_, n)| *n).unwrap_or(0);
			let seen = highest.iter().find(|(k, _)| k == c).map(|(_, n)| *n).unwrap_or(0);
			(c.to_string(), kept.max(seen))
		})
		.collect();
	// a collection of a human project (the motion asks) is counted only once it is used, so a box project's block
	// stays what round 1 wrote
	for (c, n) in &stored.counters {
		if !COLLECTIONS.contains(&c.as_str()) {
			counters.push((c.clone(), *n));
		}
	}
	let ask_high = asks.iter().filter_map(|a| a.get("id").and_then(Value::as_str)).filter_map(|id| id.strip_prefix("motion-k")).filter_map(|k| k.parse::<u64>().ok()).max();
	if let Some(high) = ask_high {
		match counters.iter_mut().find(|(c, _)| c == ASK_COLLECTION) {
			Some(slot) => slot.1 = slot.1.max(high),
			None => counters.push((ASK_COLLECTION.to_string(), high)),
		}
	}
	let edited: Vec<String> = doc
		.scene()
		.and_then(|s| s.path(&["stage", KERNEL_BLOCK_KEY, "names"]))
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter(|row| row.get("edited").and_then(Value::as_bool) == Some(true))
		.filter_map(|row| row.get("name").and_then(Value::as_str).map(str::to_string))
		.collect();
	Block { counters, ids: stored.names.into_iter().map(|b| (b.name.clone(), b.kind, b.id, edited.contains(&b.name))).collect(), asks, had_asks }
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
fn collection_ids(doc: &Document, block: &Block, kind: &str) -> Vec<String> {
	match kind {
		"thing" => id_list(doc, &["objects"]),
		"person" => id_list(doc, &["stage", "characters"]),
		"motion" => block.asks.iter().filter_map(|a| a.get("id").and_then(Value::as_str).map(str::to_string)).collect(),
		_ => id_list(doc, &["shotDocument", "shots"]),
	}
}
/// Remove the record of a name: an object, a cast row (with its take), a shot, or a motion ask's entry.
fn remove_bound(doc: &mut Document, block: &mut Block, kind: &str, id: &str) -> KernelResult<()> {
	if kind == "motion" {
		block.asks.retain(|a| a.get("id").and_then(Value::as_str) != Some(id));
		return Ok(());
	}
	remove_record(doc, kind, id)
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
		let rotation = part_rotation(k).map(|d| tidy(wrap_degrees(d)));
		parts.push(Value::obj(vec![
			("id", s(&id)),
			("shape", s("box")),
			("size", Value::Arr(size.iter().map(|v| n(tidy(*v))).collect())),
			("position", Value::Arr(position.iter().map(|v| n(tidy(*v))).collect())),
			("rotation", Value::Arr(rotation.iter().map(|v| n(*v)).collect())),
			("color", s(k.color.as_deref().unwrap_or(SCULPT_DEFAULT_COLOR))),
			("roundness", n(k.part.as_ref().and_then(|p| p.round).unwrap_or(0.1))),
		]));
	}
	Ok(parts)
}

/// A block's turn as written into the recipe: [0, turn, 0] for a turn about the vertical (box-script.mjs
/// thingRecipe), the three angles of a part turned about more axes; each to 0.001 degree.
fn part_rotation(k: &crate::value::Block) -> [f64; 3] {
	match k.part.as_ref().and_then(|p| p.rot) {
		Some(r) => r.map(|d| if d != 0.0 && !d.is_nan() { round3(d) } else { 0.0 }),
		None => [0.0, if k.turn != 0.0 && !k.turn.is_nan() { round3(k.turn) } else { 0.0 }, 0.0],
	}
}

/// Whether a thing needs the Studio's recipe functions before it can be written: a part of another shape than a
/// box, or a box with a shape's own keys (CONTRACT-HUMAN.md 3.2).
pub(crate) fn needs_recipe(t: &Thing) -> bool {
	!crate::run::effects::holds_effect(t) && t.blocks.iter().any(|k| !k.is_box())
}

/// The recipe of a thing as the script wrote it, for the host to make with the Studio's own functions
/// (`prepare`, CONTRACT-HUMAN.md 3.2): parts `b1`, `b2`, ... with `shape`, `size`, `position` (the part's middle),
/// `rotation`, `color`, `roundness` (a box's, or the one `round=` gave) and the shape's keys, each number to 0.001.
pub(crate) fn written_recipe(t: &Thing) -> Value {
	if let Some(need) = crate::run::shapes::need(t) {
		return need;
	}
	let parts = t
		.blocks
		.iter()
		.enumerate()
		.map(|(i, k)| {
			let shape = k.part.as_ref().map(|p| p.shape.clone()).unwrap_or_else(|| "box".to_string());
			let mut fields = vec![
				("id".to_string(), s(&format!("b{}", i + 1))),
				("shape".to_string(), s(&shape)),
				("size".to_string(), Value::Arr([k.w, k.h, k.d].iter().map(|v| n(round3(*v))).collect())),
				("position".to_string(), Value::Arr([k.x, k.y + k.h / 2.0, k.z].iter().map(|v| n(round3(*v))).collect())),
				("rotation".to_string(), Value::Arr(part_rotation(k).iter().map(|v| n(*v)).collect())),
				("color".to_string(), s(k.color.as_deref().unwrap_or(SCULPT_DEFAULT_COLOR))),
			];
			let round = k.part.as_ref().and_then(|p| p.round);
			if shape == "box" || round.is_some() {
				fields.push(("roundness".to_string(), n(round.unwrap_or(0.1))));
			}
			for (key, v) in k.part.as_ref().map(|p| p.keys.clone()).unwrap_or_default() {
				fields.push((key, v));
			}
			Value::Obj(fields)
		})
		.collect();
	Value::obj(vec![("version", n(1.0)), ("parts", Value::Arr(parts))])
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

/// The recipe, footprint and height the host made for a thing whose parts are not all plain boxes
/// (CONTRACT-HUMAN.md 3.2): the Studio's own answer, or its refusal at the thing's line.
fn prepared_recipe(name: &str, line: u32, prepared: Option<&[crate::human::Prepared]>, notes: &mut Notes) -> KernelResult<(Value, Value, f64)> {
	let shape = |what: &str| KernelError::new(ErrorCode::InvalidArgument, format!("the prepared recipe of {name}: {what}")).at_path(format!("$.params.recipes.{name}"));
	let Some(answer) = prepared.and_then(|list| list.iter().find(|p| p.name == name)).map(|p| &p.answer) else {
		return Err(KernelError::new(ErrorCode::Unsupported, format!("{name}: its parts are not all plain boxes, and no recipe was prepared for it: the host asks prepare {{ script }} and hands the Studio's answer to eval {{ script, recipes }}")).at_line(line));
	};
	if let Some(error) = answer.get("error") {
		let text = error.as_str().map(str::to_string).unwrap_or_else(|| error.to_json());
		return Err(fail(line, name, text));
	}
	let recipe = answer.get("recipe").filter(|r| r.get("parts").and_then(Value::as_arr).is_some_and(|p| !p.is_empty() && p.len() <= MAX_PARTS)).cloned().ok_or_else(|| shape("\"recipe\" is { version, parts: [1 to 48 parts] }"))?;
	let footprint = answer.get("footprint").filter(|f| f.get("width").and_then(Value::as_finite).is_some() && f.get("depth").and_then(Value::as_finite).is_some()).cloned().ok_or_else(|| shape("\"footprint\" is { width, depth }"))?;
	let height = answer.get("height").and_then(Value::as_finite).ok_or_else(|| shape("\"height\" is a number"))?;
	// what the Studio's tool answers of a whole recipe (CONTRACT-HUMAN.md 14): its parts, size and box check
	if let Some(said) = answer.get("said").and_then(Value::as_str) {
		notes.notes.push(format!("{name}: {said}"));
	}
	// parts the Studio's recipe functions left out are said (rule 7), as the Studio's receipt says them
	for item in answer.get("skipped").and_then(Value::as_arr).unwrap_or(&[]) {
		let id = item.get("id").and_then(Value::as_str).unwrap_or("?");
		let why = item.get("error").and_then(Value::as_str).unwrap_or("refused");
		notes.notes.push(format!("{name}: part {id} left out: {why}"));
	}
	Ok((recipe, footprint, height))
}

#[allow(clippy::too_many_arguments)]
fn write_thing(doc: &mut Document, block: &mut Block, name: &str, t: &Thing, before: &Value, line: u32, live: Option<String>, notes: &mut Notes, prepared: Option<&[crate::human::Prepared]>) -> KernelResult<bool> {
	let effect = crate::run::effects::source_of(t);
	let light = crate::run::look_words::source_of(t);
	// a name that was an effect (or a light) and is now another thing, or the other way: its old record goes and a
	// new one is made, as for a name whose kind changed (their rows hold different fields)
	let renderer_of = |doc: &Document, id: &str| doc.scene().and_then(|s| s.get("objects")).and_then(Value::as_arr).and_then(|l| l.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id))).and_then(|r| r.get("renderer").and_then(Value::as_str).map(str::to_string));
	let kind_now = if effect.is_some() { crate::effect_record::EFFECT_KIND } else if light.is_some() { crate::look_record::LIGHT_KIND } else { "sculpt" };
	let was_other = |doc: &Document, id: &str| {
		let was = renderer_of(doc, id);
		let was = was.as_deref().filter(|r| *r == crate::effect_record::EFFECT_KIND || *r == crate::look_record::LIGHT_KIND).unwrap_or("sculpt");
		was != kind_now
	};
	let live = match live {
		Some(id) if was_other(doc, &id) => {
			remove_bound(doc, block, "thing", &id)?;
			None
		}
		other => other,
	};
	if let Some(effect) = effect {
		return write_effect(doc, block, name, t, before, &effect, line, live, notes);
	}
	if let Some(light) = light {
		return write_light(doc, block, name, t, before, &light, line, live, notes);
	}
	let (recipe, footprint, height) = if needs_recipe(t) {
		prepared_recipe(name, line, prepared, notes)?
	} else {
		let parts = thing_parts(t).map_err(|m| fail(line, name, m))?;
		let (width, depth, height) = standing_box(&parts);
		(Value::obj(vec![("version", n(1.0)), ("parts", Value::Arr(parts))]), Value::obj(vec![("width", n(width)), ("depth", n(depth))]), height)
	};
	// a whole recipe is placed as the Studio's tool places it: as given, not to the centimetre (CONTRACT-HUMAN.md 14)
	let scale = crate::run::shapes::scale_of(t);
	let r2 = |v: f64| if scale.is_some() { v } else { round2(v) };
	let x = notes.clamp(line, name, "x", r2(t.at[0]), -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let y = notes.clamp(line, name, "y", r2(t.at[1]), 0.0, OBJECT_LIMIT)?;
	let z = notes.clamp(line, name, "z", r2(t.at[2]), -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let rot = wrap_angle(r2(t.turn));
	let [sx, sy, sz] = scale.unwrap_or([1.0; 3]);
	let objects = objects_mut(doc)?;
	if let Some(id) = &live {
		if let Some(row) = objects.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id)) {
			for (k, v) in [("name", s(name)), ("x", n(x)), ("y", n(y)), ("z", n(z)), ("rot", n(rot)), ("recipe", recipe), ("footprint", footprint), ("height", n(height))] {
				row.set(k, v);
			}
			if scale.is_some() {
				for (k, v) in [("scaleX", sx), ("scaleY", sy), ("scaleZ", sz)] {
					row.set(k, n(v));
				}
			}
			crate::look_record::apply_look_again(row, &t.look, before);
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
		("scaleX", n(sx)),
		("scaleY", n(sy)),
		("scaleZ", n(sz)),
		("path", Value::Null),
		("color", s(SCULPT_DEFAULT_COLOR)),
		("parent", Value::Null),
		("attach", Value::Null),
		("hidden", Value::Bool(false)),
		("recipe", recipe),
		("footprint", footprint),
		("height", n(height)),
	]));
	if let Some(row) = objects.last_mut() {
		crate::look_record::apply_look(row, &t.look);
	}
	block.bind(name, "thing", &id);
	Ok(true)
}

/// An effect's record (crate::effect_record): the row the page's `object.add { kind: "effect" }` and `object.set {
/// effect, rotation }` store, placed as given (clamped to the Studio's limits with a note); a name declared again keeps
/// its record id and the fields the script does not write (a route, a group).
#[allow(clippy::too_many_arguments)]
fn write_effect(doc: &mut Document, block: &mut Block, name: &str, t: &Thing, before: &Value, effect: &crate::run::effects::Source, line: u32, live: Option<String>, notes: &mut Notes) -> KernelResult<bool> {
	let x = notes.clamp(line, name, "x", t.at[0], -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let y = notes.clamp(line, name, "y", t.at[1], 0.0, OBJECT_LIMIT)?;
	let z = notes.clamp(line, name, "z", t.at[2], -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let (rot, rot_x, rot_z) = (wrap_angle(t.turn), wrap_angle(effect.tilt[0]), wrap_angle(effect.tilt[1]));
	let stored = crate::effect_record::stored_effect(&effect.given);
	let objects = objects_mut(doc)?;
	if let Some(id) = &live {
		if let Some(row) = objects.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id)) {
			for (k, v) in [("name", s(name)), ("x", n(x)), ("y", n(y)), ("z", n(z)), ("rot", n(rot)), ("rotX", n(rot_x)), ("rotZ", n(rot_z)), ("effect", stored)] {
				row.set(k, v);
			}
			crate::look_record::apply_look_again(row, &t.look, before);
			block.bind(name, "thing", id);
			return Ok(false);
		}
	}
	let id = block.next_id(crate::effect_record::EFFECT_KIND);
	let mut row = crate::effect_record::effect_row(&id, name, [x, y, z], rot, rot_x, rot_z, stored);
	crate::look_record::apply_look(&mut row, &t.look);
	objects.push(row);
	block.bind(name, "thing", &id);
	Ok(true)
}

/// A light's record (crate::look_record): the row the page's `object.add { kind: "<type>-light" }` and `object.set {
/// light, rotation }` store, placed as given (clamped to the Studio's limits with a note); a name declared again keeps
/// its record id. Its `aim` at a named thing or person is written once every record has its id (`aims_after`).
#[allow(clippy::too_many_arguments)]
fn write_light(doc: &mut Document, block: &mut Block, name: &str, t: &Thing, before: &Value, light: &crate::run::look_words::Source, line: u32, live: Option<String>, notes: &mut Notes) -> KernelResult<bool> {
	let x = notes.clamp(line, name, "x", t.at[0], -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let y = notes.clamp(line, name, "y", t.at[1], 0.0, OBJECT_LIMIT)?;
	let z = notes.clamp(line, name, "z", t.at[2], -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let rot = [wrap_angle(light.tilt[0]), wrap_angle(t.turn), wrap_angle(light.tilt[1])];
	let mut given = light.given.clone();
	if given.path(&["aim", "name"]).is_some() {
		given.remove("aim");
	}
	let directional = light.kind == "directional";
	if let Some(i) = given.get("intensity").and_then(Value::as_f64).filter(|i| directional && *i > crate::look_record::DIRECTIONAL_MAX) {
		notes.notes.push(format!("{name}: a directional light's intensity is at most {} (the stage key's unit), so {} is kept as {}", fmt_number(crate::look_record::DIRECTIONAL_MAX), fmt_number(i), fmt_number(crate::look_record::DIRECTIONAL_MAX)));
	}
	let mut row = crate::look_record::light_row("", name, &light.kind, [x, y, z], rot, &given);
	crate::look_record::apply_look(&mut row, &t.look);
	let objects = objects_mut(doc)?;
	if let Some(id) = &live {
		if let Some(old) = objects.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id)) {
			crate::look_record::apply_look(&mut row, &crate::look_record::kept_look(&t.look, before, old));
			row.set("id", s(id));
			for k in ["path", "parent", "attach"] {
				row.set(k, old.get(k).cloned().unwrap_or(Value::Null));
			}
			*old = row;
			block.bind(name, "thing", id);
			return Ok(false);
		}
	}
	let id = block.next_id(crate::look_record::LIGHT_KIND);
	row.set("id", s(&id));
	objects.push(row);
	block.bind(name, "thing", &id);
	Ok(true)
}

/// The `aim` of each light the run wrote that turns to a named thing or person: `{ id }` of that name's record, as
/// the page's `object.set { light: { aim: { id } } }` stores it. Refused at the light's line when the name has no
/// record.
fn aims_after(doc: &mut Document, block: &Block, run: &Run, names: &[String], line_of: &dyn Fn(&str) -> u32) -> KernelResult<()> {
	for name in names {
		let Some(Rec::Thing(t)) = run.decls.get(name).map(|d| (*d.value).clone()) else { continue };
		let Some(light) = crate::run::look_words::source_of(&t) else { continue };
		let Some(target) = light.given.path(&["aim", "name"]).and_then(Value::as_str).map(str::to_string) else { continue };
		let id = block.id_of(&target).ok_or_else(|| fail(line_of(name), name, format!("its aim {target} has no record in the scene")))?;
		let Some(own) = block.id_of(name) else { continue };
		let objects = objects_mut(doc)?;
		if let Some(row) = objects.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(&own)) {
			crate::look_record::set_light(row, &Value::obj(vec![("aim", Value::obj(vec![("id", s(&id))]))]));
		}
	}
	Ok(())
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

/// A person of a human project: a rig figure row (CONTRACT-HUMAN.md 2.1, 3.1), the fields src/scenes.js
/// createCharacterEntry writes in its order, model `x-bot-tpose`, look null (src/commands/cast.js:87-99 with the
/// look of a human project, src/scene-form.js lookForForm). Declared again it keeps its id, its take and every
/// field the script does not own; its take goes with the row's place and turn (2.3 step 2), and a note says so.
#[allow(clippy::too_many_arguments)]
fn write_rig_person(doc: &mut Document, block: &mut Block, name: &str, p: &Person, line: u32, id: Option<String>, notes: &mut Notes, said: &mut Vec<String>) -> KernelResult<bool> {
	let x = notes.clamp(line, name, "x", p.at[0], -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let z = notes.clamp(line, name, "z", p.at[1], -OBJECT_LIMIT, OBJECT_LIMIT)?;
	let rot = wrap_angle(p.face);
	let scale = p.scale.unwrap_or(1.0);
	let tint = p.color.clone().map(Value::Str).unwrap_or(Value::Null);
	let fresh = id.is_none();
	let id = match id {
		Some(id) => {
			let rows = characters_mut(doc)?;
			let row = rows.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(&id)).ok_or_else(|| fail(line, name, format!("no character {id} in the scene")))?;
			let moved = [("x", x), ("z", z), ("rot", rot)].iter().any(|(k, v)| row.get(k).and_then(Value::as_f64) != Some(*v));
			if moved && row.get("motionTake").map(|t| !t.is_null()).unwrap_or(false) {
				// the body's take goes with the row; an object the take moves has its track in the world (the Studio
				// draws it there, src/object-travel.js trackMatrix) and does not go with it
				let tracked: Vec<String> = row.path(&["motionTake", "spec", "raw", "objects"]).and_then(Value::as_obj).unwrap_or(&[]).iter().map(|(object, _)| block.ids.iter().find(|(_, _, id, _)| id == object).map(|(n, _, _, _)| n.clone()).unwrap_or_else(|| object.clone())).collect();
				said.push(if tracked.is_empty() { format!("{name}: moved with its motion") } else { format!("{name}: moved with its motion; what its motion moves ({}) stays where the motion puts it", tracked.join(", ")) });
			}
			for (k, v) in [("x", n(x)), ("z", n(z)), ("rot", n(rot)), ("tint", tint), ("scale", n(scale))] {
				row.set(k, v);
			}
			id
		}
		None => {
			let id = block.next_id("character");
			characters_mut(doc)?.push(Value::obj(vec![
				("id", s(&id)),
				("model", s(model::RIG_FIGURE_MODEL)),
				("posture", s("stand")),
				("x", n(x)),
				("y", n(0.0)),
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
				("look", Value::Null),
			]));
			id
		}
	};
	block.bind(name, "person", &id);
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
		let who = if doc.form() == Form::Human { "this kernel" } else { "box people" };
		return Err(fail(line, name, format!("over={over} is not built for {who} yet: write the shot without over= (a camera held from its start), or place a fixed camera with eye=, look= and key()")));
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

pub fn eval(doc: &mut Document, source: &str, options: EvalOptions, probe: &dyn SceneProbe, prepared: Option<&[crate::human::Prepared]>) -> KernelResult<EvalOutcome> {
	let human = doc.form() == Form::Human;
	let before = declarations_of(doc);
	let mut state = state_of(&before);
	state.human = human;
	let run = run_script(source, &state).map_err(script_error)?;
	let mut block = read_block(doc);
	let mut out = EvalOutcome::default();
	let prev_kind = |name: &str| state.decls.get(name).map(|d| d.value.kind());
	let line_of = |name: &str| run.decls.get(name).map(|d| d.line).unwrap_or(0);

	// a bound record the user removed meanwhile is made again
	let live = |doc: &Document, block: &Block, name: &str, kind: &str| -> Option<String> { block.id_of(name).filter(|id| collection_ids(doc, block, kind).contains(id)) };

	// deletions, and names whose kind changed
	let mut person_gone = false;
	let mut asks_removed: Vec<String> = Vec::new();
	for name in &run.deletes {
		if let Some(kind) = prev_kind(name) {
			if let Some(id) = live(doc, &block, name, kind) {
				if kind == "motion" {
					// the name and its ask go; a take the ask installed is a record of its person and stays (rule 7: said)
					let asks = crate::human::asks_of(doc).unwrap_or_default();
					let held: Vec<String> = asks.iter().position(|a| a.id == id).map(|at| crate::human::live_takes(doc, &asks, at)).unwrap_or_default();
					let on: Vec<String> = held.iter().map(|row| block.ids.iter().find(|(_, _, i, _)| i == row).map(|(n, _, _, _)| n.clone()).unwrap_or_else(|| row.clone())).collect();
					asks_removed.push(format!("{name}: its ask ({id}) is removed{}", if on.is_empty() { String::new() } else { format!("; the take it installed stays on {}", on.join(", ")) }));
				}
				remove_bound(doc, &mut block, kind, &id)?;
			}
			person_gone |= kind == "person";
			if kind != "motion" {
				out.removed.push(name.clone());
			}
		}
		block.unbind(name);
	}
	for name in &run.touched {
		if let (Some(was), Some(now)) = (prev_kind(name), run.decls.get(name).map(|d| d.value.kind())) {
			if was != now {
				if let Some(id) = live(doc, &block, name, was) {
					remove_bound(doc, &mut block, was, &id)?;
				}
				person_gone |= was == "person";
				block.unbind(name);
			}
		}
	}
	let mut notes = std::mem::take(&mut out.notes);
	notes.extend(asks_removed);
	// the timeline's length (a human project's `timeline(...)`): set before anything is written that reads it; what
	// the scene holds past it is checked once everything is written
	if let Some((frames, _)) = run.timeline {
		let frames = frames as u32;
		if frames != doc.frame_count() || doc.scene().and_then(|s| s.path(&["shotDocument", "frameCount"])).is_none() && frames != model::DEFAULT_FRAME_COUNT {
			shot_document_mut(doc)?.set("frameCount", n(frames as f64));
			notes.push(format!("timeline: {} frames ({} s)", frames, fmt_number(math::round_to(frames as f64 / FPS, 2))));
		}
	}
	// the stage's look (a human project's `stage(...)`): the page's stage.applyLighting then stage.set, line by line
	if !run.stage.is_empty() {
		let stage = stage_mut(doc)?;
		let (fields, changed, dropped) = crate::stage_record::apply_told(stage, &run.stage);
		if changed {
			for (k, v) in fields {
				stage.set(k, v);
			}
			notes.push(crate::stage_record::told(stage));
		}
		notes.extend(dropped);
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
			// the look the declaration said at the earlier eval (a field it said is the script's; crate::look_record)
			let before = match state.decls.get(&name).map(|d| (*d.value).clone()) {
				Some(Rec::Thing(was)) => was.look,
				_ => Value::Null,
			};
			let fresh = write_thing(doc, &mut block, &name, &t, &before, line_of(&name), id, &mut clamp, prepared)?;
			if fresh {
				out.added.push(name);
			} else {
				out.changed.push(name);
			}
		}
		let mut said = Vec::new();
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
			if p.rig {
				fresh = write_rig_person(doc, &mut block, &name, &p, line_of(&name), id, &mut clamp, &mut said)?;
			} else {
				if id.is_none() {
					// the first person a script declares takes a box person of the stage that no name binds
					let bound: Vec<String> = block.ids.iter().map(|(_, _, id, _)| id.clone()).collect();
					if let Some(free) = doc.characters().into_iter().find(|c| c.is_box_person() && !bound.contains(&c.id)) {
						id = Some(free.id);
						fresh = true;
					}
				}
				write_person(doc, &mut block, probe, &name, &p, line_of(&name), id, &mut clamp)?;
			}
			if fresh {
				out.added.push(name);
			} else {
				out.changed.push(name);
			}
		}
		clamp.notes.extend(said);
		if things_changed {
			people_moved = true;
		}
	}
	// lights that turn to a named thing or person: the name's record id, once every record has one
	aims_after(doc, &block, &run, &of("thing"), &line_of)?;
	for name in of("thing") {
		let row = block.id_of(&name).and_then(|id| doc.scene().and_then(|s| s.get("objects")).and_then(Value::as_arr).and_then(|l| l.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(&id)).cloned()));
		if let Some(text) = row.and_then(|r| crate::look_record::look_told(&name, &r)) {
			notes.push(text);
		}
	}
	// things that move over time and what goes with them: routes and carriers (crate::moving, CONTRACT.md 21)
	let bound: Vec<(String, String)> = block.ids.iter().map(|(n, _, id, _)| (n.clone(), id.clone())).collect();
	crate::moving::apply(doc, &bound, &run, &state, &run.touched, probe, &mut notes)?;
	// the frames a thing is shown on (`shown(from, to)`): a vis track in the take that holds it (crate::span_record)
	crate::span_record::apply(doc, &bound, &run, &state, &mut out.changed, &mut out.same, &mut notes)?;
	// motion asked in words (a human project): no record, an ask in the kernel block that the host answers
	for name in of("motion") {
		if !changed(doc, &block, &name) {
			// the same request again asks nothing new; of an ask the host answered, the eval says how it stands, so
			// a motion that was not installed is not taken for asked again (one that waits is in the waiting line)
			let asks = crate::human::asks_of(doc).unwrap_or_default();
			if let Some(at) = block.id_of(&name).and_then(|id| asks.iter().position(|a| a.id == id)).filter(|at| asks[*at].status != crate::human::AskStatus::Asked) {
				notes.push(format!("{name} ({}): {}; the same request again asks nothing new", asks[at].id, crate::human::ask_state(doc, &asks, at)));
			}
			continue;
		}
		let decl = run.decls.get(&name).map(|d| d.value.clone());
		let Some(Rec::Motion(m)) = decl.as_deref().cloned() else { continue };
		// an earlier ask of this name that nothing answered yet is replaced by the new one; an answered one stays as
		// the record of what was asked and made
		if let Some(old) = live(doc, &block, &name, "motion") {
			if block.asks.iter().any(|a| a.get("id").and_then(Value::as_str) == Some(&old) && a.get("status").and_then(Value::as_str) == Some("asked")) {
				block.asks.retain(|a| a.get("id").and_then(Value::as_str) != Some(&old));
			}
		}
		let mut who: Vec<(String, String)> = Vec::new();
		for person in m.who.clone().unwrap_or_default() {
			let id = block.id_of(&person).ok_or_else(|| fail(line_of(&name), &name, format!("{person} has no record in the scene")))?;
			who.push((person, id));
		}
		let id = block.next_id(ASK_COLLECTION);
		let frames = m.frames.map(n).unwrap_or(Value::Null);
		block.asks.push(Value::obj(vec![
			("id", s(&id)),
			("name", s(&name)),
			("words", s(&m.words)),
			("who", Value::Arr(who.iter().map(|(_, id)| s(id)).collect())),
			("frames", frames.clone()),
			("status", s("asked")),
			("revision", n(options.revision as f64)),
		]));
		block.bind(&name, "motion", &id);
		out.asks.push(Value::obj(vec![
			("id", s(&id)),
			("name", s(&name)),
			("words", s(&m.words)),
			("who", Value::Arr(who.iter().map(|(p, id)| Value::obj(vec![("name", s(p)), ("id", s(id))])).collect())),
			("frames", frames),
		]));
	}
	// an ask the host has not answered names the people its declaration names, as they are in the scene now (a shot's
	// subjects follow the names the same way, below): a person deleted and declared again has a new id, and a host
	// handed the old one would install on a row that is gone. A named person who is not in the scene is left out and
	// a note says so; an ask left with none of the people it names cannot be made, so it goes with its name.
	let waiting: Vec<(String, Vec<String>)> = run.decls.items.iter().filter_map(|(name, d)| if let Rec::Motion(m) = &*d.value { m.who.clone().map(|who| (name.clone(), who)) } else { None }).collect();
	for (name, who) in waiting {
		let Some(id) = block.ids.iter().find(|(n, kind, _, _)| *n == name && kind == "motion").map(|(_, _, id, _)| id.clone()) else { continue };
		let Some(at) = block.asks.iter().position(|a| a.get("id").and_then(Value::as_str) == Some(&id) && a.get("status").and_then(Value::as_str) == Some("asked")) else { continue };
		let is_person = |n: &String| run.decls.get(n).map(|d| d.value.kind()) == Some("person");
		let here: Vec<(String, String)> = who.iter().filter(|n| is_person(n)).filter_map(|n| block.id_of(n).map(|id| (n.clone(), id))).collect();
		let ids: Vec<Value> = here.iter().map(|(_, id)| s(id)).collect();
		if block.asks[at].get("who").and_then(Value::as_arr) == Some(ids.as_slice()) {
			continue;
		}
		let gone: Vec<&str> = who.iter().filter(|n| !here.iter().any(|(h, _)| h == *n)).map(String::as_str).collect();
		if here.is_empty() {
			block.asks.remove(at);
			block.unbind(&name);
			notes.push(format!("{name}: its ask ({id}) is removed: {} not in the scene, and it names no one else", if gone.len() == 1 { format!("{} is", gone[0]) } else { format!("{} are", gone.join(", ")) }));
			continue;
		}
		block.asks[at].set("who", Value::Arr(ids));
		if !gone.is_empty() {
			notes.push(format!("{name}: {} not in the scene: its ask ({id}) now names {}", if gone.len() == 1 { format!("{} is", gone[0]) } else { format!("{} are", gone.join(", ")) }, here.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")));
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
	if let Some((frames, line)) = run.timeline {
		timeline_fits(doc, &block, &run, frames, line)?;
	}
	out.notes = notes;
	let mut queries = Vec::new();
	for q in &run.queries {
		queries.push(match q {
			crate::run::RunQuery::Facts { names, line } => Query::Facts { names: names.clone(), line: *line },
			crate::run::RunQuery::Gap { text, line } => Query::Gap { text: text.clone(), line: *line },
			crate::run::RunQuery::GapBodies { names, line } => Query::Gap { text: gap_of_bodies(doc, &block, &run, probe, names), line: *line },
		});
	}
	out.queries = queries;
	write_block(doc, &block, &run)?;
	Ok(out)
}

/// `timeline(n)` refused at its line when a shot, a box person's pin or an installed take of the scene would end
/// past the new length (CONTRACT-HUMAN.md 3.3; the base cut or moved the shots, src/commands/shot.js:170-176).
fn timeline_fits(doc: &Document, block: &Block, run: &Run, frames: f64, line: u32) -> KernelResult<()> {
	let name_of = |id: &str| block.ids.iter().find(|(_, _, i, _)| i == id).map(|(n, _, _, _)| n.clone()).unwrap_or_else(|| id.to_string());
	let mut past: Vec<String> = Vec::new();
	let mut need = 0.0f64;
	let mut seen_shots: Vec<String> = Vec::new();
	for (name, d) in &run.decls.items {
		if let Rec::Shot(shot) = &*d.value {
			seen_shots.extend(block.id_of(name));
			if shot.end > frames {
				past.push(format!("shot {name} ends at frame {}", fmt_number(shot.end - 1.0)));
				need = need.max(shot.end);
			}
		}
	}
	for shot in doc.shots() {
		if !seen_shots.contains(&shot.id) && shot.end_frame > frames - 1.0 {
			past.push(format!("shot {} ends at frame {}", name_of(&shot.id), fmt_number(shot.end_frame)));
			need = need.max(shot.end_frame + 1.0);
		}
	}
	for c in doc.characters() {
		if let Some(last) = c.waypoints.iter().map(|w| w.frame).fold(None, |a: Option<f64>, f| Some(a.map_or(f, |a| a.max(f)))) {
			if c.is_box_person() && last > frames - 1.0 {
				past.push(format!("{} has a pin at frame {}", name_of(&c.id), fmt_number(last)));
				need = need.max(last + 1.0);
			}
		}
		let take = doc.character_value(&c.id).and_then(|row| row.path(&["motionTake", "spec", "frames"])).and_then(Value::as_finite);
		if let Some(take) = take.filter(|t| *t > frames) {
			past.push(format!("{}'s take is {} frames", name_of(&c.id), fmt_number(take)));
			need = need.max(take);
		}
	}
	if past.is_empty() {
		return Ok(());
	}
	Err(KernelError::new(ErrorCode::Script, format!("timeline({}): shorter than what the scene holds: {}; the timeline needs at least {} frames", fmt_number(frames), past.join("; "), fmt_number(need))).at_line(line))
}

/// The text of `gap(a, b)` where a rig figure is one side: its box is the body's at frame 0, read from the
/// document through the measurement (CONTRACT-HUMAN.md 3.5); a thing's box is its declared value's.
fn gap_of_bodies(doc: &Document, block: &Block, run: &Run, probe: &dyn SceneProbe, names: &[String]) -> String {
	let head = format!("gap({})", names.join(", "));
	let mut boxes = Vec::new();
	for name in names {
		let Some(d) = run.decls.get(name) else { return format!("{head}: {name} is not in the scene") };
		match &*d.value {
			Rec::Thing(t) => {
				let b = crate::value::thing_bounds(t);
				boxes.push(([b.minx, b.miny, b.minz], [b.maxx, b.maxy, b.maxz]));
			}
			Rec::Person(_) => {
				let Some(c) = block.id_of(name).and_then(|id| character_view(doc, &id)) else { return format!("{head}: {name} has no record in the scene") };
				match probe.figure_bounds(doc, &c, 0.0) {
					Ok(b) => boxes.push((b.min, b.max)),
					Err(e) => return format!("{head}: not measured: {}", e.message),
				}
			}
			other => return format!("{head}: {name} is a {}", other.kind()),
		}
	}
	let (a, b) = (boxes[0], boxes[1]);
	let gap = |i: usize| crate::value::js_math_max(&[0.0, a.0[i] - b.1[i], b.0[i] - a.1[i]]);
	let value = math::hypot3(gap(0), gap(1), gap(2));
	format!("{head} = {} m{}", fmt_number(round3(value)), if value == 0.0 { " (their boxes touch or overlap)" } else { "" })
}

/// The shots framed from their subjects (a size word) framed again after a motion was installed (`fulfil`,
/// CONTRACT-HUMAN.md 4.5). An installed take puts its body somewhere else at a shot's first frame than where the
/// body stood when the shot was framed: a change of the people the shot is framed from, as a person an eval moved
/// is (CONTRACT.md 6.3). `took`: the cast rows whose take the answer set. Only a shot that names one of them is
/// framed again, from its own declared intent, at its first frame; a shot with a fixed camera and a shot whose
/// record a page edited keep their camera. Answers the names framed again and one note per shot that could not be
/// framed (its camera stays as it was, and the note says why).
pub(crate) fn reframe_after_install(doc: &mut Document, probe: &dyn SceneProbe, took: &[String]) -> KernelResult<(Vec<String>, Vec<String>)> {
	let mut block = read_block(doc);
	let counters_before = block.counters.clone();
	let names = doc.kernel_block().names;
	let people: Vec<(&str, &str)> = names.iter().filter(|n| n.kind == "person").map(|n| (n.name.as_str(), n.id.as_str())).collect();
	let live = id_list(doc, &["shotDocument", "shots"]);
	let (mut reframed, mut notes) = (Vec::new(), Vec::new());
	for binding in names.iter().filter(|n| n.kind == "shot" && live.contains(&n.id)) {
		let Some(Rec::Shot(shot)) = crate::value::rec_from_value(&binding.value) else { continue };
		let Some(intent) = &shot.intent else { continue };
		if block.ids.iter().any(|(n, _, _, edited)| *n == binding.name && *edited) {
			continue;
		}
		let subject_ids: Vec<String> = match &shot.subjects {
			Some(list) => list.iter().filter_map(|s| people.iter().find(|(n, _)| n == s).map(|(_, id)| id.to_string())).collect(),
			None => people.iter().map(|(_, id)| id.to_string()).collect(),
		};
		if !subject_ids.iter().any(|id| took.contains(id)) {
			continue;
		}
		match frame_shot(doc, &mut block, probe, &binding.id, &subject_ids, shot.start, None, Some(intent)) {
			Ok(()) => reframed.push(binding.name.clone()),
			Err(f) => notes.push(format!("{}: not framed again, its camera stays: {}", binding.name, f.message)),
		}
	}
	// a camera key made here took its id from the counters
	if block.counters != counters_before {
		if let Some(kernel) = doc.scene_mut().and_then(|s| s.get_mut("stage")).and_then(|s| s.get_mut(KERNEL_BLOCK_KEY)) {
			kernel.set("counters", Value::Obj(block.counters.iter().map(|(c, k)| (c.clone(), n(*k as f64))).collect()));
		}
	}
	Ok((reframed, notes))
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
	let mut fields = vec![("version", n(model::KERNEL_BLOCK_VERSION)), ("counters", counters), ("names", Value::Arr(names)), ("vars", vars), ("macros", macros)];
	if block.had_asks || !block.asks.is_empty() {
		fields.push(("asks", Value::Arr(block.asks.clone())));
	}
	let kernel = Value::obj(fields);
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
