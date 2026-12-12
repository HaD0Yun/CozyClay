//! The project document and typed, read-only views of the records the kernel interprets (CONTRACT.md, "Document
//! model"). The document is the JSON the Studio saves and loads (`.cclayproject`, src/project.js
//! createProjectDocument). It is held as a `Value`, so every field the kernel does not know stays where it was.
//! A view is decoded on request; all writes go through `ops` on the `Value`.

use crate::error::{ErrorCode, KernelError, KernelResult};
use crate::json::{self, Value};

/// The project file version this kernel reads and writes (src/project.js PROJECT_VERSION).
pub const PROJECT_VERSION: f64 = 5.0;
/// The scene list version (src/scenes.js SCENES_VERSION).
pub const SCENES_VERSION: f64 = 5.0;
/// The shot document version (src/shot-authoring.js SHOT_AUTHORING_VERSION).
pub const SHOT_DOCUMENT_VERSION: f64 = 8.0;
/// Frames per second of every timeline (src/timeline-defaults.js TIMELINE_FPS).
pub const FPS: f64 = 24.0;
/// The timeline of a scene that stores no length: 15 s (src/timeline-defaults.js DEFAULT_DURATION_S x TIMELINE_FPS).
pub const DEFAULT_FRAME_COUNT: u32 = 360;
/// Timeline bounds in frames (src/shot-authoring.js FRAME_COUNT_MIN, FRAME_COUNT_MAX).
pub const FRAME_COUNT_MIN: u32 = 24;
pub const FRAME_COUNT_MAX: u32 = 28800;
/// The model id of a box person (src/scenes.js PROXY_FIGURE_MODEL).
pub const BOX_PERSON_MODEL: &str = "proxy-figure";
/// The model of a rig figure (src/scenes.js:45): the cast kind cc-body reads (CONTRACT-HUMAN.md 2).
pub const RIG_FIGURE_MODEL: &str = "x-bot-tpose";
/// The body a new human project's rig figures are scaled against: the cube look's, the Studio's default look
/// (src/lowvis/studio/figure.js:18, :26). Written as the stage's `figureBody` (src/scenes.js:262-277), without
/// which a Studio of that look would read the rows as of the rig's own body and resize them.
pub const DEFAULT_FIGURE_BODY: f64 = 0.943;
/// Drawn height of each rig look at body size one, with the arms down (metres).
pub const FIGURE_HEIGHTS: [(&str, f64); 9] = [("block", 1.7385), ("box", 1.8104), ("capsule", 1.8111), ("stick", 1.8046), ("man", 1.7679), ("woman", 1.7635), ("cube", 1.7524), ("slab", 1.7526), ("slab-core", 1.7526)];
/// The renderer of an object made of parts (src/scene-objects.js SCULPT_KIND).
pub const SCULPT_RENDERER: &str = "sculpt";
/// Where the kernel keeps its own state inside a scene's stage envelope (CONTRACT.md, "The kernel block").
pub const KERNEL_BLOCK_KEY: &str = "kernel";
pub const KERNEL_BLOCK_VERSION: f64 = 1.0;

/// The form of a project (src/scene-form.js): absent or unknown reads as `Human`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
	Human,
	Box,
}

impl Form {
	pub fn as_str(self) -> &'static str {
		match self {
			Form::Human => "human",
			Form::Box => "box",
		}
	}
	pub fn parse(text: &str) -> Option<Form> {
		match text {
			"human" => Some(Form::Human),
			"box" => Some(Form::Box),
			_ => None,
		}
	}
}

/// A posture of a box person (src/scenes.js POSTURES); anything else reads as `Stand`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
	Stand,
	Sit,
	Lie,
}

impl Posture {
	pub fn as_str(self) -> &'static str {
		match self {
			Posture::Stand => "stand",
			Posture::Sit => "sit",
			Posture::Lie => "lie",
		}
	}
	pub fn parse(text: &str) -> Option<Posture> {
		match text {
			"stand" => Some(Posture::Stand),
			"sit" => Some(Posture::Sit),
			"lie" => Some(Posture::Lie),
			_ => None,
		}
	}
}

/// The camera gate and the delivered frame of a scene (src/shot.js SENSOR_FORMATS, SHOT_ASPECT_RATIOS).
#[derive(Clone, Debug, PartialEq)]
pub struct Filmback {
	pub sensor_id: String,
	pub sensor_width_mm: f64,
	pub sensor_height_mm: f64,
	/// The stage's `shotAspect` key, such as "16:9".
	pub aspect_key: String,
	/// Width over height of the delivered frame.
	pub aspect: f64,
}

impl Filmback {
	/// The gate height the output aspect leaves on the sensor, mm (src/shot.js usedSensorHeightMm).
	pub fn used_height_mm(&self) -> f64 {
		self.sensor_height_mm.min(self.sensor_width_mm / self.aspect)
	}
}

/// (id, width mm, height mm): src/shot.js SENSOR_FORMATS.
pub const SENSOR_FORMATS: [(&str, f64, f64); 4] = [("super16", 12.52, 7.41), ("super35", 24.89, 18.66), ("fullFrame", 36.0, 24.0), ("65mm", 52.63, 23.01)];
pub const DEFAULT_SENSOR: &str = "fullFrame";
pub const DEFAULT_ASPECT_KEY: &str = "16:9";

/// Width over height of an aspect key (src/shot.js SHOT_ASPECT_RATIOS); an unknown key is 16:9.
pub fn aspect_ratio(key: &str) -> f64 {
	match key {
		"16:9" => 16.0 / 9.0,
		"2.39:1" => 2.39,
		"9:16" => 9.0 / 16.0,
		"1:1" => 1.0,
		"4:3" => 4.0 / 3.0,
		"12:7" => 12.0 / 7.0,
		"fal 480P" => 832.0 / 480.0,
		_ => 16.0 / 9.0,
	}
}

/// One part of a sculpt recipe (src/sculpt-recipe.js). `size` is [x, y, z] metres, `position` the part's middle in
/// the object's frame, `rotation` [x, y, z] degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct SculptPart {
	pub id: String,
	pub shape: String,
	pub size: [f64; 3],
	pub position: [f64; 3],
	pub rotation: [f64; 3],
	pub color: Option<String>,
	/// A box with no field beyond id, shape, size, position, rotation, color and roundness: what a scene script
	/// makes, and the only part the kernel measures and draws in round 1. Roundness is not interpreted: the part
	/// is its declared flat box.
	pub plain_box: bool,
}

/// A scene object record (src/scene-objects.js normalizeSceneObject). Angles in degrees, lengths in metres.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectRecord {
	pub id: String,
	pub name: String,
	pub renderer: String,
	pub x: f64,
	pub y: f64,
	pub z: f64,
	/// Yaw: 0 faces +z, positive toward +x. Applied with rotX and rotZ in XYZ order (src/box-person-probe.js recordMatrix).
	pub rot: f64,
	pub rot_x: f64,
	pub rot_z: f64,
	pub scale_x: f64,
	pub scale_y: f64,
	pub scale_z: f64,
	pub color: Option<String>,
	pub parent: Option<String>,
	pub hidden: bool,
	/// The record has a travel path (`path` is not null): placed per frame, not interpreted in round 1.
	pub routed: bool,
	/// The record rides a character's bone (`attach` is not null): not interpreted in round 1.
	pub attached: bool,
	/// { width, depth } of the standing box, metres, as stored.
	pub footprint: Option<(f64, f64)>,
	pub height: Option<f64>,
	/// The recipe's parts, for a sculpt; empty for every other renderer.
	pub parts: Vec<SculptPart>,
}

impl ObjectRecord {
	/// Whether the kernel measures and draws this object in round 1: a sculpt made only of plain boxes, standing in
	/// the world (no parent, route or carrier). Anything else is carried and named in `Document::uninterpreted`.
	pub fn interpreted(&self) -> bool {
		self.renderer == SCULPT_RENDERER && !self.parts.is_empty() && self.parts.iter().all(|p| p.plain_box) && !self.routed && !self.attached && self.parent.is_none()
	}
}

/// A pin of a root path (src/root-path.js): what the figure is at `frame`.
#[derive(Clone, Debug, PartialEq)]
pub struct Waypoint {
	pub id: String,
	pub frame: f64,
	pub x: f64,
	pub z: f64,
	/// Degrees; absent or null: the figure faces the way it arrives.
	pub heading: Option<f64>,
	/// Absent: the posture before it holds.
	pub posture: Option<Posture>,
	/// Height of the pin over the floor; absent: the height before it holds.
	pub y: Option<f64>,
}

/// A cast row (src/scenes.js createCharacterEntry).
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterRecord {
	pub id: String,
	pub model: String,
	pub posture: Posture,
	pub x: f64,
	pub y: f64,
	pub z: f64,
	/// Yaw in degrees: 0 faces +z, positive toward +x.
	pub rot: f64,
	pub hidden: bool,
	pub parent: Option<String>,
	/// "#rrggbb", or none for the model's default colour.
	pub tint: Option<String>,
	pub scale: f64,
	pub look: Option<String>,
	pub waypoints: Vec<Waypoint>,
	/// The row has Pose-mode placement keys (`placementKeys`, src/motion/placement-keys.js): they win over the
	/// root path in the Studio and are not interpreted in round 1.
	pub has_placement_keys: bool,
	/// The row stores a take (`motionTake` is not null).
	pub has_take: bool,
}

impl CharacterRecord {
	/// A box person: the only cast kind the kernel measures and draws in round 1.
	pub fn is_box_person(&self) -> bool {
		self.model == BOX_PERSON_MODEL
	}
	/// A row of the rig figure's model. Whether the kernel reads its body is cc-body's answer (an imported
	/// character and an edited take are carried): CONTRACT-HUMAN.md 2.3.
	pub fn is_rig_model(&self) -> bool {
		self.model == RIG_FIGURE_MODEL
	}
}

/// A camera framing (src/camera-move.js captureFraming): position in metres, yaw and pitch in RADIANS in the
/// Studio's YXZ free-look convention (the camera looks along (-sin yaw cos pitch, sin pitch, -cos yaw cos pitch)),
/// vertical field of view in degrees on the used gate, roll in degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct Framing {
	pub pos: [f64; 3],
	pub yaw: f64,
	pub pitch: f64,
	pub fov_deg: f64,
	pub roll_deg: f64,
}

/// A camera key of a shot (src/shot-authoring.js repairKeys). `ease` paces the segment that leaves the key.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraKey {
	pub id: String,
	pub frame: f64,
	pub ease: Option<String>,
	pub framing: Framing,
}

/// A shot (src/shot-authoring.js repairShots). `end_frame` is the last frame the shot owns (inclusive).
#[derive(Clone, Debug, PartialEq)]
pub struct ShotRecord {
	pub id: String,
	pub name: String,
	pub start_frame: f64,
	pub end_frame: f64,
	pub subject_ids: Vec<String>,
	pub camera_keys: Vec<CameraKey>,
	/// "keys", "follow" or "rail" (src/camera-block.js). Only "keys" is interpreted in round 1.
	pub camera_mode: String,
}

/// A name a scene script declared, bound to the record it made.
#[derive(Clone, Debug, PartialEq)]
pub struct NameBinding {
	pub name: String,
	/// "thing", "person" or "shot".
	pub kind: String,
	/// The id of the record in the document.
	pub id: String,
	/// The statement as last written, for `inspect`.
	pub source: String,
	/// The declared value as the language holds it (CONTRACT.md, "Declared values").
	pub value: Value,
}

/// The kernel's own state in a scene (`stage.kernel`): id counters and what the scene scripts declared.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct KernelBlock {
	/// (collection, last number given): the next id of a collection is `<collection>-k<n + 1>`.
	pub counters: Vec<(String, u64)>,
	pub names: Vec<NameBinding>,
	/// Plain values a script named (`k = 2.5`), in declaration order.
	pub vars: Vec<(String, Value)>,
	/// `def` statements as written, in declaration order: (name, source).
	pub macros: Vec<(String, String)>,
}

/// A record or field the kernel carries through unchanged and does not measure or draw (rule 7: it is named).
#[derive(Clone, Debug, PartialEq)]
pub struct Uninterpreted {
	/// "character", "object", "shot" or "scene".
	pub what: String,
	pub id: String,
	pub reason: String,
}

/// A project document.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
	pub root: Value,
}

fn invalid(message: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidDocument, message)
}
fn num(v: &Value, key: &str, fallback: f64) -> f64 {
	v.get(key).and_then(Value::as_finite).unwrap_or(fallback)
}
fn text(v: &Value, key: &str) -> Option<String> {
	v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}
fn vec3(v: Option<&Value>, fallback: [f64; 3]) -> [f64; 3] {
	let mut out = fallback;
	if let Some(items) = v.and_then(Value::as_arr) {
		for (i, item) in items.iter().take(3).enumerate() {
			if let Some(n) = item.as_finite() {
				out[i] = n;
			}
		}
	}
	out
}
fn present(v: &Value, key: &str) -> bool {
	v.get(key).map(|x| !x.is_null()).unwrap_or(false)
}

const PLAIN_BOX_KEYS: [&str; 7] = ["id", "shape", "size", "position", "rotation", "color", "roundness"];

impl Document {
	/// Read a project file. Accepted: project version 5 with scene list version 5 (what the Studio of the base
	/// commit writes). An older file is migrated by the Studio's own reader (src/project.js readProjectDocument,
	/// src/scenes.js migrateScenesDocument), not here; a newer one is refused.
	pub fn parse(text: &str) -> KernelResult<Document> {
		Document::from_value(json::parse(text)?)
	}

	pub fn from_value(root: Value) -> KernelResult<Document> {
		if root.as_obj().is_none() {
			return Err(invalid("a project document is a JSON object"));
		}
		if root.get("app").and_then(Value::as_str) != Some("cozyclay") || root.get("kind").and_then(Value::as_str) != Some("project") {
			return Err(invalid("not a project document: app must be \"cozyclay\" and kind \"project\""));
		}
		if root.get("version").and_then(Value::as_f64) != Some(PROJECT_VERSION) {
			return Err(invalid("the kernel reads project version 5; open an older file in the Studio and save it"));
		}
		let scenes = root.get("scenes").ok_or_else(|| invalid("the document has no scenes"))?;
		if scenes.get("version").and_then(Value::as_f64) != Some(SCENES_VERSION) {
			return Err(invalid("the kernel reads scene list version 5; open an older file in the Studio and save it"));
		}
		let list = scenes.get("scenes").and_then(Value::as_arr).ok_or_else(|| invalid("scenes.scenes must be a list"))?;
		for scene in list {
			if scene.get("id").and_then(Value::as_str).is_none() || scene.get("objects").and_then(Value::as_arr).is_none() {
				return Err(invalid("every scene needs an id and an objects list"));
			}
			if let Some(shots) = scene.get("shotDocument").filter(|d| !d.is_null()) {
				if shots.get("version").and_then(Value::as_f64) != Some(SHOT_DOCUMENT_VERSION) {
					return Err(invalid("the kernel reads shot document version 8; open an older file in the Studio and save it"));
				}
			}
		}
		Ok(Document { root })
	}

	/// A new project with one empty scene, as the Studio makes a blank project of this form (src/project.js
	/// createProjectDocument over src/scenes.js createSceneDocument). The scene id is "scene-k1"; `savedAt` is
	/// left out (no clock in the kernel).
	pub fn new_project(form: Form) -> Document {
		let key_light = Value::obj(vec![("x", Value::num(6.0)), ("y", Value::num(9.0)), ("z", Value::num(4.0)), ("intensity", Value::num(0.9)), ("warmth", Value::num(0.0)), ("color", Value::Null)]);
		let lighting = Value::obj(vec![
			("preset", Value::str("studio")),
			("sky", Value::Null),
			("skyTop", Value::Null),
			("ambient", Value::num(1.0)),
			("hemiSky", Value::str("#ffffff")),
			("hemiGround", Value::str("#5a5d64")),
			("fill", Value::num(1.0)),
			("fog", Value::num(0.0)),
			("exposure", Value::num(1.0)),
			("shadowSoftness", Value::num(0.0)),
			("envLight", Value::num(0.0)),
			("ao", Value::num(0.0)),
			("hdr", Value::Null),
			("hdrRotation", Value::num(0.0)),
			("hdrIntensity", Value::num(1.0)),
			("hdrBackground", Value::Bool(true)),
		]);
		let mut stage_head = vec![("characters", Value::Arr(vec![]))];
		if form == Form::Human {
			stage_head.push(("figureBody", Value::num(DEFAULT_FIGURE_BODY)));
		}
		let mut stage_fields = stage_head;
		stage_fields.extend(vec![
			("hasCharSheet", Value::Bool(false)),
			("floor", Value::Bool(true)),
			("environmentImage", Value::Null),
			("environment", Value::str("")),
			("style", Value::str("")),
			("hasEnvSheet", Value::Bool(false)),
			("shotAspect", Value::str(DEFAULT_ASPECT_KEY)),
			("cameraPresetId", Value::Null),
			("sensorId", Value::str(DEFAULT_SENSOR)),
			("keyLight", key_light),
			("lighting", lighting),
		]);
		let stage = Value::obj(stage_fields);
		let scene = Value::obj(vec![("id", Value::str("scene-k1")), ("name", Value::str("SCENE 01")), ("objects", Value::Arr(vec![])), ("shotDocument", Value::Null), ("stage", stage)]);
		let scenes = Value::obj(vec![("version", Value::num(SCENES_VERSION)), ("activeSceneId", Value::str("scene-k1")), ("scenes", Value::Arr(vec![scene]))]);
		let workflow = Value::obj(vec![("version", Value::num(1.0)), ("nodes", Value::Arr(vec![])), ("edges", Value::Arr(vec![]))]);
		Document {
			root: Value::obj(vec![
				("app", Value::str("cozyclay")),
				("kind", Value::str("project")),
				("version", Value::num(PROJECT_VERSION)),
				("name", Value::str("Untitled")),
				("castStyle", Value::str("hybrid")),
				("form", Value::str(form.as_str())),
				("scenes", scenes),
				("workspace", Value::Null),
				("workflow", workflow),
				("resources", Value::obj(vec![("assets", Value::Arr(vec![]))])),
			]),
		}
	}

	/// Compact JSON text.
	pub fn to_json(&self) -> String {
		self.root.to_json()
	}
	/// The text of a project file: two-space indent, as the Studio writes it.
	pub fn to_json_pretty(&self) -> String {
		self.root.to_json_pretty(2)
	}

	pub fn form(&self) -> Form {
		self.root.get("form").and_then(Value::as_str).and_then(Form::parse).unwrap_or(Form::Human)
	}

	/// The index of the scene the kernel works on: the one `scenes.activeSceneId` names, else the first
	/// (src/scenes.js activeSceneIndex).
	pub fn active_scene_index(&self) -> Option<usize> {
		let list = self.root.path(&["scenes", "scenes"])?.as_arr()?;
		if list.is_empty() {
			return None;
		}
		let active = self.root.path(&["scenes", "activeSceneId"]).and_then(Value::as_str);
		Some(list.iter().position(|scene| scene.get("id").and_then(Value::as_str) == active && active.is_some()).unwrap_or(0))
	}
	/// The active scene: `{ id, name, objects, shotDocument, stage }`.
	pub fn scene(&self) -> Option<&Value> {
		let at = self.active_scene_index()?;
		self.root.path(&["scenes", "scenes"])?.as_arr()?.get(at)
	}
	pub fn scene_mut(&mut self) -> Option<&mut Value> {
		let at = self.active_scene_index()?;
		self.root.get_mut("scenes")?.get_mut("scenes")?.as_arr_mut()?.get_mut(at)
	}

	/// The timeline length in frames: the shot document's `frameCount` (rounded, 24 to 28800), else 360.
	pub fn frame_count(&self) -> u32 {
		let stored = self.scene().and_then(|s| s.path(&["shotDocument", "frameCount"])).and_then(Value::as_finite);
		match stored {
			Some(n) => (crate::math::round(n).max(FRAME_COUNT_MIN as f64).min(FRAME_COUNT_MAX as f64)) as u32,
			None => DEFAULT_FRAME_COUNT,
		}
	}

	pub fn filmback(&self) -> Filmback {
		let stage = self.scene().and_then(|s| s.get("stage"));
		let sensor = stage.and_then(|s| s.get("sensorId")).and_then(Value::as_str).unwrap_or(DEFAULT_SENSOR);
		let (id, width, height) = SENSOR_FORMATS.iter().find(|(id, _, _)| *id == sensor).copied().unwrap_or(SENSOR_FORMATS[2]);
		let key = stage.and_then(|s| s.get("shotAspect")).and_then(Value::as_str).unwrap_or(DEFAULT_ASPECT_KEY);
		Filmback { sensor_id: id.to_string(), sensor_width_mm: width, sensor_height_mm: height, aspect_key: key.to_string(), aspect: aspect_ratio(key) }
	}

	/// The active scene's objects, in document order.
	pub fn objects(&self) -> Vec<ObjectRecord> {
		let rows = self.scene().and_then(|s| s.get("objects")).and_then(Value::as_arr).unwrap_or(&[]);
		rows.iter().filter_map(object_of).collect()
	}
	/// The active scene's cast, in document order.
	pub fn characters(&self) -> Vec<CharacterRecord> {
		let rows = self.scene().and_then(|s| s.path(&["stage", "characters"])).and_then(Value::as_arr).unwrap_or(&[]);
		rows.iter().filter_map(character_of).collect()
	}
	/// The cast row `id` of the active scene as the document holds it, every field (a take, an imported rig).
	pub fn character_value(&self, id: &str) -> Option<&Value> {
		let rows = self.scene().and_then(|s| s.path(&["stage", "characters"])).and_then(Value::as_arr).unwrap_or(&[]);
		rows.iter().find(|row| row.get("id").and_then(Value::as_str) == Some(id))
	}
	/// The object record `id` of the active scene as the document holds it, every field.
	pub fn object_value(&self, id: &str) -> Option<&Value> {
		let rows = self.scene().and_then(|s| s.get("objects")).and_then(Value::as_arr).unwrap_or(&[]);
		rows.iter().find(|row| row.get("id").and_then(Value::as_str) == Some(id))
	}
	/// The active scene's shots, in document order (start order in a document the Studio wrote).
	pub fn shots(&self) -> Vec<ShotRecord> {
		let rows = self.scene().and_then(|s| s.path(&["shotDocument", "shots"])).and_then(Value::as_arr).unwrap_or(&[]);
		rows.iter().filter_map(shot_of).collect()
	}

	/// The kernel's own state in the active scene; empty when the document has none (a document the kernel has
	/// not written, or one a Studio without the kernel saved over).
	pub fn kernel_block(&self) -> KernelBlock {
		let mut block = KernelBlock::default();
		let Some(stored) = self.scene().and_then(|s| s.path(&["stage", KERNEL_BLOCK_KEY])) else { return block };
		for (collection, n) in stored.get("counters").and_then(Value::as_obj).unwrap_or(&[]) {
			if let Some(n) = n.as_finite().filter(|n| *n >= 0.0) {
				block.counters.push((collection.clone(), n as u64));
			}
		}
		for row in stored.get("names").and_then(Value::as_arr).unwrap_or(&[]) {
			if let (Some(name), Some(kind), Some(id)) = (text(row, "name"), text(row, "kind"), text(row, "id")) {
				block.names.push(NameBinding { name, kind, id, source: row.get("source").and_then(Value::as_str).unwrap_or("").to_string(), value: row.get("value").cloned().unwrap_or(Value::Null) });
			}
		}
		for row in stored.get("vars").and_then(Value::as_arr).unwrap_or(&[]) {
			if let Some(name) = text(row, "name") {
				block.vars.push((name, row.get("value").cloned().unwrap_or(Value::Null)));
			}
		}
		for row in stored.get("macros").and_then(Value::as_arr).unwrap_or(&[]) {
			if let (Some(name), Some(source)) = (text(row, "name"), text(row, "source")) {
				block.macros.push((name, source));
			}
		}
		block
	}

	/// What the document holds that the kernel carries and does not interpret in round 1, by record.
	pub fn uninterpreted(&self) -> Vec<Uninterpreted> {
		let mut out = Vec::new();
		let scene_count = self.root.path(&["scenes", "scenes"]).and_then(Value::as_arr).map(|l| l.len()).unwrap_or(0);
		if let (Some(active), true) = (self.active_scene_index(), scene_count > 1) {
			for (i, scene) in self.root.path(&["scenes", "scenes"]).and_then(Value::as_arr).unwrap_or(&[]).iter().enumerate() {
				if i != active {
					out.push(Uninterpreted { what: "scene".into(), id: scene.get("id").and_then(Value::as_str).unwrap_or("").into(), reason: "not the active scene: carried".into() });
				}
			}
		}
		for c in self.characters() {
			if !c.is_box_person() {
				out.push(Uninterpreted { what: "character".into(), id: c.id, reason: format!("model {}: a rig character, carried; not measured, not drawn", c.model) });
			} else if c.has_placement_keys {
				out.push(Uninterpreted { what: "character".into(), id: c.id, reason: "placement keys: carried; the root path is measured without them".into() });
			} else if c.parent.is_some() {
				out.push(Uninterpreted { what: "character".into(), id: c.id, reason: "rides an object (its parent): drawn, and told in a travel fact, where the object's travel carries it; its other facts are measured where its own numbers put it, without that travel".into() });
			}
		}
		for o in self.objects() {
			if !o.interpreted() {
				let reason = if o.renderer != SCULPT_RENDERER {
					format!("renderer {}: carried; not measured, not drawn", o.renderer)
				} else if crate::route::travel_placed(&o, self.form() == Form::Human) {
					let drawn = if o.parts.iter().all(|p| p.plain_box) { "drawn there" } else { "drawn there as its bounding box (its parts are not plain boxes)" };
					format!("placed per frame by its route or the route of the object it goes with: {drawn} and told in a travel fact; no other fact reads it")
				} else if o.routed || o.attached || o.parent.is_some() {
					"placed per frame (route, carrier or parent): carried; not measured, not drawn".to_string()
				} else {
					"a part that is not a plain box: carried; not measured, not drawn".to_string()
				};
				out.push(Uninterpreted { what: "object".into(), id: o.id, reason });
			}
		}
		for s in self.shots() {
			if s.camera_mode != "keys" {
				out.push(Uninterpreted { what: "shot".into(), id: s.id, reason: format!("camera mode {}: carried; its camera is not sampled", s.camera_mode) });
			} else if s.camera_keys.is_empty() {
				out.push(Uninterpreted { what: "shot".into(), id: s.id, reason: "no camera key: its camera is not sampled, its framing not measured, and it cannot be drawn".into() });
			}
		}
		out
	}
}

fn object_of(row: &Value) -> Option<ObjectRecord> {
	let id = text(row, "id")?;
	let footprint = row.get("footprint").and_then(|f| Some((f.get("width")?.as_finite()?, f.get("depth")?.as_finite()?)));
	let parts = row
		.path(&["recipe", "parts"])
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|part| {
			let shape = part.get("shape").and_then(Value::as_str).unwrap_or("").to_string();
			let known = part.as_obj().map(|fields| fields.iter().all(|(k, _)| PLAIN_BOX_KEYS.contains(&k.as_str()))).unwrap_or(false);
			SculptPart {
				id: part.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
				plain_box: shape == "box" && known,
				shape,
				size: vec3(part.get("size"), [0.0; 3]),
				position: vec3(part.get("position"), [0.0; 3]),
				rotation: vec3(part.get("rotation"), [0.0; 3]),
				color: text(part, "color"),
			}
		})
		.collect();
	Some(ObjectRecord {
		name: text(row, "name").unwrap_or_else(|| id.clone()),
		id,
		renderer: text(row, "renderer").unwrap_or_default(),
		x: num(row, "x", 0.0),
		y: num(row, "y", 0.0),
		z: num(row, "z", 0.0),
		rot: num(row, "rot", 0.0),
		rot_x: num(row, "rotX", 0.0),
		rot_z: num(row, "rotZ", 0.0),
		scale_x: num(row, "scaleX", 1.0),
		scale_y: num(row, "scaleY", 1.0),
		scale_z: num(row, "scaleZ", 1.0),
		color: text(row, "color"),
		parent: text(row, "parent"),
		hidden: row.get("hidden").and_then(Value::as_bool) == Some(true),
		routed: present(row, "path"),
		attached: present(row, "attach"),
		footprint,
		height: row.get("height").and_then(Value::as_finite),
		parts,
	})
}

fn character_of(row: &Value) -> Option<CharacterRecord> {
	let id = text(row, "id")?;
	let waypoints = row
		.path(&["layer", "waypoints"])
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter_map(|pin| {
			Some(Waypoint {
				id: pin.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
				frame: pin.get("frame")?.as_finite()?,
				x: pin.get("x")?.as_finite()?,
				z: pin.get("z")?.as_finite()?,
				heading: pin.get("heading").and_then(Value::as_finite),
				posture: pin.get("posture").and_then(Value::as_str).and_then(Posture::parse),
				y: pin.get("y").and_then(Value::as_finite),
			})
		})
		.collect();
	let scale = num(row, "scale", 1.0);
	Some(CharacterRecord {
		id,
		model: text(row, "model").unwrap_or_default(),
		posture: row.get("posture").and_then(Value::as_str).and_then(Posture::parse).unwrap_or(Posture::Stand),
		x: num(row, "x", 0.0),
		y: num(row, "y", 0.0),
		z: num(row, "z", 0.0),
		rot: num(row, "rot", 0.0),
		hidden: row.get("hidden").and_then(Value::as_bool) == Some(true),
		parent: text(row, "parent"),
		tint: text(row, "tint"),
		scale: if scale > 0.0 { scale } else { 1.0 },
		look: text(row, "look"),
		waypoints,
		has_placement_keys: row.get("placementKeys").and_then(Value::as_arr).map(|keys| !keys.is_empty()).unwrap_or(false),
		has_take: present(row, "motionTake"),
	})
}

fn shot_of(row: &Value) -> Option<ShotRecord> {
	let id = text(row, "id")?;
	let camera_keys = row
		.get("cameraKeys")
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter_map(|key| {
			let framing = key.get("framing")?;
			let pos = framing.get("pos")?;
			Some(CameraKey {
				id: key.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
				frame: key.get("frame")?.as_finite()?,
				ease: text(key, "ease"),
				framing: Framing {
					pos: [pos.get("x")?.as_finite()?, pos.get("y")?.as_finite()?, pos.get("z")?.as_finite()?],
					yaw: framing.get("yaw")?.as_finite()?,
					pitch: framing.get("pitch")?.as_finite()?,
					fov_deg: framing.get("fovDeg")?.as_finite()?,
					roll_deg: num(framing, "rollDeg", 0.0),
				},
			})
		})
		.collect();
	Some(ShotRecord {
		name: text(row, "name").unwrap_or_else(|| id.clone()),
		id,
		start_frame: row.get("startFrame")?.as_finite()?,
		end_frame: row.get("endFrame")?.as_finite()?,
		subject_ids: row.get("subjectIds").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
		camera_keys,
		camera_mode: row.path(&["camera", "mode"]).and_then(Value::as_str).unwrap_or("keys").to_string(),
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_new_project_is_a_valid_empty_box_project() {
		let doc = Document::new_project(Form::Box);
		let again = Document::parse(&doc.to_json_pretty()).unwrap();
		assert_eq!(again, doc);
		assert_eq!(doc.form(), Form::Box);
		assert_eq!(doc.frame_count(), 360);
		assert!(doc.objects().is_empty() && doc.characters().is_empty() && doc.shots().is_empty());
		assert_eq!(doc.kernel_block(), KernelBlock::default());
		let filmback = doc.filmback();
		assert_eq!((filmback.sensor_id.as_str(), filmback.aspect_key.as_str()), ("fullFrame", "16:9"));
		assert_eq!(filmback.used_height_mm(), 20.25);
	}

	#[test]
	fn other_documents_are_refused_with_a_reason() {
		for text in ["[]", "{}", r#"{"app":"cozyclay","kind":"project","version":4,"scenes":{"version":5,"scenes":[]}}"#, r#"{"app":"cozyclay","kind":"project","version":5,"scenes":{"version":6,"scenes":[]}}"#, r#"{"app":"other","kind":"project","version":5}"#] {
			assert_eq!(Document::parse(text).unwrap_err().code, ErrorCode::InvalidDocument, "{text}");
		}
	}

	#[test]
	fn the_kernel_block_reads_back() {
		let mut doc = Document::new_project(Form::Box);
		let block = json::parse(r#"{"version":1,"counters":{"sculpt":2,"character":1},"names":[{"name":"table","kind":"thing","id":"sculpt-k1","source":"table = box(1, 1, 1)","value":{"kind":"thing"}}],"vars":[{"name":"n","value":4}],"macros":[{"name":"seat","source":"def seat(x) = box(x, 1, 1)"}]}"#).unwrap();
		doc.scene_mut().unwrap().get_mut("stage").unwrap().set(KERNEL_BLOCK_KEY, block);
		let read = Document::parse(&doc.to_json()).unwrap().kernel_block();
		assert_eq!(read.counters, vec![("sculpt".to_string(), 2), ("character".to_string(), 1)]);
		assert_eq!(read.names[0].id, "sculpt-k1");
		assert_eq!(read.vars, vec![("n".to_string(), Value::num(4.0))]);
		assert_eq!(read.macros[0].0, "seat");
	}
}
