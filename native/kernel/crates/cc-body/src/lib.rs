//! cc-body: where each part of a rig figure is at a frame, read from the document alone (CONTRACT-HUMAN.md,
//! sections 2 and 5). The single source for cc-measure (body facts, a shot's subjects) and cc-render (the figure).
//!
//! A rig figure is a cast row of model `x-bot-tpose` that is no imported character. Its motion is the take the row
//! saves (`motionTake`): the encoded raw track at `motionTake.spec.raw` holds 65 local bone turns and the Hips
//! place per frame, in the world as installed; the row's own place and turn carry it from where the take was
//! installed (`motionTake.placement`) to where the row stands now. Nothing here makes motion: a body with no take
//! has no pose in the document, and the kernel says so (`BodyState::NoTake`).
//!
//! The rig's rest places, the 17 joints, the toe and sole points and each look's drawn parts are data read from
//! the base's own files by `fixtures-human/generate.mjs` into `data/body-data.json`; no number is typed here.
//!
//! Arithmetic is `+ - * /` and `sqrt` only (no sine or cosine but `cc_doc::math`'s), so the same document gives the
//! same bits natively and in WASM.

use std::sync::OnceLock;

use cc_doc::math;
use cc_doc::model::{CharacterRecord, Document};
use cc_doc::probe::Aabb;
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

/// The model id of the rig figure (src/scenes.js:45 NEW_CHARACTER_MODEL, src/lowvis/studio/take.js:10 TRACK_RIG).
pub const RIG_FIGURE_MODEL: &str = "x-bot-tpose";
/// The 17 joints of the lowvis figure (src/lowvis/rig17.js), in clip order.
pub const JOINT_COUNT: usize = 17;
/// The bones of the rig a raw track holds a turn for (native/kernel/crates/cc-motion/rigs/x-bot-tpose.json).
pub const BONE_COUNT: usize = 65;
/// The schema names of a saved take the kernel reads (src/domains/motion/take-source.js:19-20,
/// src/motion-v4/track/codec.js:9).
pub const TAKE_SCHEMA: &str = "cozyclay.take.v3";
pub const SPEC_SCHEMA: &str = "cozyclay.motion-spec.v1";
pub const RAW_TRACK_SCHEMA: &str = "cozyclay.raw-track.v1";
/// The tables this crate embeds (rig, joints, tips, toe, sole, looks): written by fixtures-human/generate.mjs.
pub const BODY_DATA: &str = include_str!("../data/body-data.json");
/// A raw track's frame rate (codec.js:12 FPS).
pub const TRACK_FPS: f64 = 24.0;
/// The take's body size and the row's agree within this (src/motion-v4/editor/install-action.js:37).
pub const SIZE_TOLERANCE: f64 = 1e-6;
/// The box person's width and depth at its standing height (src/proxy-figure-shape.js:7-21: 0.5 x 0.22 at 1.7 m):
/// the box a rig figure with no take is told and drawn as, scaled to the look's standing height.
pub const NO_TAKE_BOX: [f64; 3] = [0.5, 1.7, 0.22];

/// One bone of the rig at rest: lengths in METRES (the file holds centimetres).
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
	pub name: String,
	/// Index of the parent bone; none for the Hips.
	pub parent: Option<usize>,
	pub local_pos: [f64; 3],
	pub local_quat: [f64; 4],
	pub world_quat: [f64; 4],
}

/// One of the 17 joints: the rig bone of its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
	pub name: String,
	pub parent: Option<usize>,
	/// Index into `Tables::bones`.
	pub bone: usize,
	/// Rest world place, metres, at the rig's own size.
	pub rest: [f64; 3],
}

/// A drawn part of a look: the box round what the look draws on one joint, in that joint's frame at the rig's own
/// size (src/lowvis/engine-simple/body-parts.js bodyParts).
#[derive(Clone, Debug, PartialEq)]
pub struct LookPart {
	/// The joint's name.
	pub name: String,
	pub joint: usize,
	/// Centre from the joint, metres.
	pub centre: [f64; 3],
	/// Half sizes, metres.
	pub half: [f64; 3],
}

/// One convex solid a look draws on a joint (src/lowvis/looks/solids.js, as src/lowvis/pi/inside.mjs reads it), in
/// that joint's frame at the rig's own size.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
	pub joint: usize,
	/// The box round it: centre and half sizes.
	pub centre: [f64; 3],
	pub half: [f64; 3],
	/// Its corners.
	pub corners: Vec<[f64; 3]>,
	/// Its face normals.
	pub normals: Vec<[f64; 3]>,
	/// Its edges: the two corners and the normals of the two faces that meet there.
	pub edges: Vec<(usize, usize, [f64; 3], [f64; 3])>,
}

/// A look: the body it stands for, its drawn parts and the solids they are boxes round.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
	pub name: String,
	/// The look's body as a share of the rig's own (src/lowvis/studio/figure.js:18 BODY; 1 for a look without one).
	pub body: f64,
	/// How tall the look stands at the rig's own body (body size 1), metres, to the millimetre (figure.js:23 STANDS,
	/// :65 standingHeight of a row whose scale times the look's body is 1). A row stands `stands x scale x body`.
	pub stands: f64,
	pub parts: Vec<LookPart>,
	/// The convex solids the look draws (the hands left out), each on its joint.
	pub solids: Vec<Solid>,
}

/// Everything in `BODY_DATA`.
#[derive(Clone, Debug, PartialEq)]
pub struct Tables {
	pub bones: Vec<Bone>,
	pub joints: Vec<Joint>,
	/// The far end of the head, each hand and each foot at rest (rig17.js TIPS), by joint name.
	pub tips: Vec<(String, [f64; 3])>,
	/// The toe tip and the sole from the ankle joint at rest (engine-simple/solve.js:41-42 TOE, SOLE).
	pub toe: [f64; 3],
	pub sole: [f64; 3],
	pub looks: Vec<Look>,
	pub default_look: String,
}

impl Tables {
	/// The index of the joint of this name.
	pub fn joint(&self, name: &str) -> Option<usize> {
		self.joints.iter().position(|j| j.name == name)
	}
	/// The rest place of a tip (rig17.js TIPS) by joint name.
	pub fn tip(&self, name: &str) -> Option<[f64; 3]> {
		self.tips.iter().find(|(n, _)| n == name).map(|(_, p)| *p)
	}
	/// The look of this name.
	pub fn look(&self, name: &str) -> Option<&Look> {
		self.looks.iter().find(|l| l.name == name)
	}
}

fn bad_data(what: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidDocument, format!("body-data.json: {what}"))
}

fn vec_n<const N: usize>(v: Option<&Value>, what: &str) -> KernelResult<[f64; N]> {
	let list = v.and_then(Value::as_arr).ok_or_else(|| bad_data(what))?;
	if list.len() != N {
		return Err(bad_data(what));
	}
	let mut out = [0.0; N];
	for (i, item) in list.iter().enumerate() {
		out[i] = item.as_finite().ok_or_else(|| bad_data(what))?;
	}
	Ok(out)
}

fn parse_tables() -> KernelResult<Tables> {
	let data = cc_doc::json::parse(BODY_DATA)?;
	let cm = 0.01;
	let mut bones = Vec::new();
	for b in data.path(&["rig", "bones"]).and_then(Value::as_arr).ok_or_else(|| bad_data("rig.bones"))? {
		let parent = b.get("parent").and_then(Value::as_f64).ok_or_else(|| bad_data("bone parent"))?;
		let local: [f64; 3] = vec_n(b.get("localPos"), "localPos")?;
		bones.push(Bone {
			name: b.get("name").and_then(Value::as_str).ok_or_else(|| bad_data("bone name"))?.to_string(),
			parent: if parent < 0.0 { None } else { Some(parent as usize) },
			local_pos: [local[0] * cm, local[1] * cm, local[2] * cm],
			local_quat: vec_n(b.get("localQuat"), "localQuat")?,
			world_quat: vec_n(b.get("worldQuat"), "worldQuat")?,
		});
	}
	if bones.len() != BONE_COUNT || bones.iter().enumerate().any(|(i, b)| b.parent.is_some_and(|p| p >= i)) {
		return Err(bad_data("the rig's bones are not 65 with parents first"));
	}
	let mut joints = Vec::new();
	for j in data.get("joints").and_then(Value::as_arr).ok_or_else(|| bad_data("joints"))? {
		let parent = j.get("parent").and_then(Value::as_f64).ok_or_else(|| bad_data("joint parent"))?;
		let bone = j.get("bone").and_then(Value::as_f64).ok_or_else(|| bad_data("joint bone"))?;
		if bone < 0.0 || bone as usize >= BONE_COUNT {
			return Err(bad_data("joint bone"));
		}
		joints.push(Joint {
			name: j.get("name").and_then(Value::as_str).ok_or_else(|| bad_data("joint name"))?.to_string(),
			parent: if parent < 0.0 { None } else { Some(parent as usize) },
			bone: bone as usize,
			rest: vec_n(j.get("rest"), "joint rest")?,
		});
	}
	if joints.len() != JOINT_COUNT {
		return Err(bad_data("17 joints"));
	}
	let mut tips = Vec::new();
	for (name, p) in data.get("tips").and_then(Value::as_obj).ok_or_else(|| bad_data("tips"))? {
		tips.push((name.clone(), vec_n(Some(p), "tip")?));
	}
	let mut looks = Vec::new();
	for (name, l) in data.get("looks").and_then(Value::as_obj).ok_or_else(|| bad_data("looks"))? {
		let mut parts = Vec::new();
		for p in l.get("parts").and_then(Value::as_arr).ok_or_else(|| bad_data("look parts"))? {
			let joint = p.get("joint").and_then(Value::as_f64).ok_or_else(|| bad_data("part joint"))? as usize;
			if joint >= JOINT_COUNT {
				return Err(bad_data("part joint"));
			}
			parts.push(LookPart { name: p.get("name").and_then(Value::as_str).unwrap_or("").to_string(), joint, centre: vec_n(p.get("c"), "part c")?, half: vec_n(p.get("h"), "part h")? });
		}
		let mut solids = Vec::new();
		for o in l.get("solids").and_then(Value::as_arr).unwrap_or(&[]) {
			let joint = o.get("joint").and_then(Value::as_f64).ok_or_else(|| bad_data("solid joint"))? as usize;
			let points = |key: &str| -> KernelResult<Vec<[f64; 3]>> { o.get(key).and_then(Value::as_arr).ok_or_else(|| bad_data(key))?.iter().map(|p| vec_n(Some(p), key)).collect() };
			let corners = points("v")?;
			let mut edges = Vec::new();
			for e in o.get("e").and_then(Value::as_arr).ok_or_else(|| bad_data("e"))? {
				let e = e.as_arr().filter(|e| e.len() == 4).ok_or_else(|| bad_data("edge"))?;
				let (i, j) = (e[0].as_f64().unwrap_or(-1.0), e[1].as_f64().unwrap_or(-1.0));
				if i < 0.0 || j < 0.0 || i as usize >= corners.len() || j as usize >= corners.len() {
					return Err(bad_data("edge corner"));
				}
				edges.push((i as usize, j as usize, vec_n(Some(&e[2]), "edge normal")?, vec_n(Some(&e[3]), "edge normal")?));
			}
			if joint >= JOINT_COUNT || corners.is_empty() {
				return Err(bad_data("solid"));
			}
			solids.push(Solid { joint, centre: vec_n(o.get("c"), "solid c")?, half: vec_n(o.get("h"), "solid h")?, corners, normals: points("n")?, edges });
		}
		looks.push(Look { name: name.clone(), body: l.get("body").and_then(Value::as_finite).unwrap_or(1.0), stands: l.get("stands").and_then(Value::as_finite).ok_or_else(|| bad_data("stands"))?, parts, solids });
	}
	Ok(Tables { bones, joints, tips, toe: vec_n(data.get("toe"), "toe")?, sole: vec_n(data.get("sole"), "sole")?, looks, default_look: data.get("defaultLook").and_then(Value::as_str).unwrap_or("cube").to_string() })
}

/// The tables, parsed once from `BODY_DATA`.
pub fn tables() -> KernelResult<&'static Tables> {
	static TABLES: OnceLock<Result<Tables, KernelError>> = OnceLock::new();
	TABLES.get_or_init(parse_tables).as_ref().map_err(Clone::clone)
}

/// The look a document's rig figures are measured and drawn in: the one whose body the stage's `figureBody`
/// names (src/scenes.js:262-277; absent: the rig's own body, the block look), else the default look.
pub fn look_of(doc: &Document) -> KernelResult<&'static Look> {
	let t = tables()?;
	let named = doc.scene().and_then(|s| s.path(&["stage", "figureBody"])).and_then(Value::as_finite);
	let found = match named {
		None => t.look("block"),
		Some(body) => t.looks.iter().find(|l| l.body == body).or_else(|| t.look(&t.default_look)),
	};
	found.ok_or_else(|| bad_data("no look"))
}

/// A track of one object a take moves or shows (src/motion-v4/track/codec.js:6-7).
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectTrack {
	pub object_id: String,
	/// The object's base pivot per frame, world metres (frames x 3); none for a track that only shows or hides.
	pub pos: Option<Vec<f32>>,
	/// Its turn per frame (frames x 4, [x, y, z, w]).
	pub quat: Option<Vec<f32>>,
	/// 1 shown, 0 hidden, per frame.
	pub vis: Option<Vec<u8>>,
}

/// What a take keeps of the motion it was compiled from (src/lowvis/studio/install.js:282, `spec.lowvis`).
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
	/// The motion run's name.
	pub name: String,
	/// The id the writer gave this character.
	pub writer_id: String,
	/// The writer's scene and spec, as written.
	pub scene: Value,
	pub spec: Value,
	/// `{ <prop id of the scene>: <object id> }`, in the document's order.
	pub ties: Vec<(String, String)>,
}

/// A saved take, decoded.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
	pub take_id: Option<String>,
	pub frames: u32,
	/// The body size the track is of, as a share of the rig's own (codec.js:4-5; 1 when the track names none).
	pub scale: f64,
	/// Where the row stood when the take went in: position in metres, yaw in degrees.
	pub placed_at: [f64; 3],
	pub placed_yaw: f64,
	/// frames x BONE_COUNT x 4 local quaternions; the Hips one is its world turn as installed.
	pub rot: Vec<f32>,
	/// frames x 3: the Hips joint's world place as installed, divided by `scale`.
	pub hips: Vec<f32>,
	pub objects: Vec<ObjectTrack>,
	pub kept: Option<Kept>,
}

/// What the document says of one rig figure's motion.
#[derive(Clone, Debug, PartialEq)]
pub enum BodyState {
	/// A take the kernel reads.
	Posed(Box<Take>),
	/// No take: the document holds no pose of this body.
	NoTake,
	/// A take or an edit the kernel does not read; the text is the reason told (CONTRACT-HUMAN.md 2.3).
	NotRead(String),
}

/// One rig figure of the active scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
	pub id: String,
	/// The row's scale times its look's body: its size as a share of the rig's own (figure.js:60 bodyScale).
	pub size: f64,
	pub tint: Option<String>,
	pub state: BodyState,
	/// Where the row stands now (`x`, `y`, `z`): the rig root's place, which carries the take (2.3 step 2).
	pub at: [f64; 3],
	/// The row's yaw now (`rot`), degrees.
	pub yaw: f64,
}

/// The 17 joints of a body at one frame, in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
	/// Metres.
	pub joints: [[f64; 3]; JOINT_COUNT],
	/// Each joint's turn FROM REST, [x, y, z, w] (the clip convention, rig17.js:4-6).
	pub quats: [[f64; 4]; JOINT_COUNT],
}

/// A drawn part of a body at one frame: an oriented box in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct PartBox {
	pub name: String,
	pub joint: usize,
	pub centre: [f64; 3],
	pub quat: [f64; 4],
	pub half: [f64; 3],
}

/// Where a take puts an object at one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectPose {
	/// The middle of its underside, world metres; none when the track only shows or hides.
	pub pivot: Option<[f64; 3]>,
	pub quat: Option<[f64; 4]>,
	pub shown: bool,
}

// ---- quaternions, written as rig17.js writes them (the same products in the same order) -----------------------

/// a x b (rig17.js qMul).
pub fn q_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
	[
		a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
		a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
		a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
		a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
	]
}

/// v turned by q (rig17.js qRotate, term for term).
pub fn q_rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
	let (a0, a1, a2, a3) = (q[0], q[1], q[2], q[3]);
	let (v0, v1, v2) = (v[0], v[1], v[2]);
	let t0 = a3 * v0 + a0 * 0.0 + a1 * v2 - a2 * v1;
	let t1 = a3 * v1 - a0 * v2 + a1 * 0.0 + a2 * v0;
	let t2 = a3 * v2 + a0 * v1 - a1 * v0 + a2 * 0.0;
	let t3 = a3 * 0.0 - a0 * v0 - a1 * v1 - a2 * v2;
	let (c0, c1, c2) = (-a0, -a1, -a2);
	[t3 * c0 + t0 * a3 + t1 * c2 - t2 * c1, t3 * c1 - t0 * c2 + t1 * a3 + t2 * c0, t3 * c2 + t0 * c1 - t1 * c0 + t2 * a3]
}

/// The conjugate (the inverse of a unit quaternion).
pub fn q_conj(q: [f64; 4]) -> [f64; 4] {
	[-q[0], -q[1], -q[2], q[3]]
}

/// The turn of `deg` degrees about +y.
pub fn yaw_quat(deg: f64) -> [f64; 4] {
	let half = deg * math::PI / 180.0 / 2.0;
	[0.0, math::sin(half), 0.0, math::cos(half)]
}

fn q_norm(q: [f64; 4]) -> [f64; 4] {
	let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
	let l = if l > 0.0 { l } else { 1.0 };
	[q[0] / l, q[1] / l, q[2] / l, q[3] / l]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn times(a: [f64; 3], k: f64) -> [f64; 3] {
	[a[0] * k, a[1] * k, a[2] * k]
}

// ---- reading a row --------------------------------------------------------------------------------------------

fn set_field(row: &Value, key: &str) -> bool {
	match row.get(key) {
		None | Some(Value::Null) => false,
		Some(Value::Obj(f)) => !f.is_empty(),
		Some(Value::Arr(a)) => !a.is_empty(),
		Some(Value::Bool(b)) => *b,
		Some(_) => true,
	}
}

/// Whether a cast row is a rig figure the kernel reads: model `x-bot-tpose` and no imported rig. The text of an
/// `Err` is the reason told for a row it does not read (an imported rig, another model).
pub fn rig_figure(doc: &Document, character: &CharacterRecord) -> Result<(), String> {
	let row = doc.character_value(&character.id);
	let imported = row.is_some_and(|r| set_field(r, "adaptedRig") || set_field(r, "rigImport")) || character.model.starts_with("rig-");
	if imported {
		return Err(format!("an imported rig (model {}): carried, not measured, not drawn", character.model));
	}
	if character.model != RIG_FIGURE_MODEL {
		return Err(format!("model {}: a rig the kernel does not read: carried, not measured, not drawn", character.model));
	}
	Ok(())
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn invalid(what: &str, why: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidDocument, format!("{what}: {why}"))
}

/// Bytes from base64 as codec.js:37 fromBase64 reads them.
pub fn decode_bytes(text: &str, what: &str) -> KernelResult<Vec<u8>> {
	let b = text.as_bytes();
	if b.len() % 4 != 0 {
		return Err(invalid(what, "is not base64"));
	}
	let n = b.len();
	let pad = if text.ends_with("==") { 2 } else if text.ends_with('=') { 1 } else { 0 };
	let len = n / 4 * 3 - pad;
	let mut out = Vec::with_capacity(len);
	let mut code = [255u8; 128];
	for (i, c) in B64.iter().enumerate() {
		code[*c as usize] = i as u8;
	}
	let mut i = 0;
	while i < n {
		let mut t: u32 = 0;
		for k in i..i + 4 {
			let ch = b[k];
			let v = if k >= n - pad { 0 } else if ch < 128 && code[ch as usize] != 255 { code[ch as usize] } else { return Err(invalid(what, "is not base64")) };
			t = (t << 6) | v as u32;
		}
		out.push((t >> 16) as u8);
		if out.len() < len {
			out.push(((t >> 8) & 255) as u8);
		}
		if out.len() < len {
			out.push((t & 255) as u8);
		}
		i += 4;
	}
	out.truncate(len);
	Ok(out)
}

/// `count` little-endian Float32 numbers from base64 (codec.js:60-71); a text of another length or with a number
/// that is not finite is `INVALID_DOCUMENT`.
pub fn decode_floats(base64: &str, count: usize, what: &str) -> KernelResult<Vec<f32>> {
	let bytes = decode_bytes(base64, what)?;
	if bytes.len() != count * 4 {
		return Err(invalid(what, &format!("has {} bytes; {count} floats need {}", bytes.len(), count * 4)));
	}
	let mut out = Vec::with_capacity(count);
	for (i, c) in bytes.chunks_exact(4).enumerate() {
		let v = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
		if !v.is_finite() {
			return Err(invalid(what, &format!("[{i}] is not a finite number")));
		}
		out.push(v);
	}
	Ok(out)
}

fn object_tracks(raw: &Value, frames: usize) -> KernelResult<Vec<ObjectTrack>> {
	let mut out = Vec::new();
	let Some(objects) = raw.get("objects") else { return Ok(out) };
	let Some(fields) = objects.as_obj() else { return Err(invalid("objects", "must be an object")) };
	for (id, track) in fields {
		let vis = match track.get("vis").and_then(Value::as_str) {
			Some(text) => {
				let v = decode_bytes(text, &format!("objects.{id}.vis"))?;
				if v.len() != frames || v.iter().any(|b| *b > 1) {
					return Err(invalid(&format!("objects.{id}.vis"), &format!("must be {frames} bytes of 0 or 1")));
				}
				Some(v)
			}
			None => None,
		};
		let (pos, quat) = match (track.get("pos").and_then(Value::as_str), track.get("quat").and_then(Value::as_str)) {
			(Some(p), Some(q)) => (Some(decode_floats(p, frames * 3, &format!("objects.{id}.pos"))?), Some(decode_floats(q, frames * 4, &format!("objects.{id}.quat"))?)),
			_ if vis.is_some() => (None, None),
			_ => return Err(invalid(&format!("objects.{id}"), "must be { pos, quat, vis? } or { vis }")),
		};
		out.push(ObjectTrack { object_id: id.clone(), pos, quat, vis });
	}
	Ok(out)
}

fn kept_of(spec: &Value) -> Option<Kept> {
	let l = spec.get("lowvis")?;
	let writer_id = l.get("as").and_then(Value::as_str).unwrap_or("").to_string();
	let ties = l.get("ties").and_then(Value::as_obj).map(|f| f.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
	Some(Kept { name: l.get("name").and_then(Value::as_str).unwrap_or("").to_string(), writer_id, scene: l.get("scene").cloned().unwrap_or(Value::Null), spec: l.get("spec").cloned().unwrap_or(Value::Null), ties })
}

/// The raw track of a take, decoded and checked as codec.js:82-100 decodeRawTrack checks it.
fn decode_take(take: &Value) -> Result<Take, String> {
	let t = tables().map_err(|e| e.message)?;
	let raw = take.path(&["spec", "raw"]).ok_or_else(|| "its take holds no raw track (a compiled spec): carried, not measured, not drawn".to_string())?;
	let bad = |why: String| format!("its raw track does not read: {why}: carried, not measured, not drawn");
	if raw.get("schema").and_then(Value::as_str) != Some(RAW_TRACK_SCHEMA) {
		return Err(bad(format!("schema must be \"{RAW_TRACK_SCHEMA}\"")));
	}
	if raw.get("rig").and_then(Value::as_str) != Some(RIG_FIGURE_MODEL) {
		return Err(bad(format!("rig must be {RIG_FIGURE_MODEL}")));
	}
	if raw.get("fps").and_then(Value::as_f64) != Some(TRACK_FPS) {
		return Err(bad("fps must be 24".into()));
	}
	let frames = raw.get("frames").and_then(Value::as_f64).filter(|f| *f >= 1.0 && f.fract() == 0.0 && *f <= 1e7).ok_or_else(|| bad("frames must be a positive integer".into()))? as usize;
	let names = raw.get("bones").and_then(Value::as_arr).unwrap_or(&[]);
	if names.len() != BONE_COUNT || names.iter().zip(&t.bones).any(|(n, b)| n.as_str() != Some(b.name.as_str())) {
		return Err(bad(format!("bones must be the {BONE_COUNT} {RIG_FIGURE_MODEL} bones in rig order")));
	}
	let scale = match raw.get("scale") {
		None => 1.0,
		Some(v) => v.as_finite().filter(|s| *s > 0.0).ok_or_else(|| bad("scale must be a number over 0".into()))?,
	};
	let rot = decode_floats(raw.get("rot").and_then(Value::as_str).unwrap_or("?"), frames * BONE_COUNT * 4, "rot").map_err(|e| bad(e.message))?;
	let hips = decode_floats(raw.get("hips").and_then(Value::as_str).unwrap_or("?"), frames * 3, "hips").map_err(|e| bad(e.message))?;
	let objects = object_tracks(raw, frames).map_err(|e| bad(e.message))?;
	let placement = take.get("placement");
	let placed_at = placement.and_then(|p| p.get("position")).and_then(Value::as_arr).filter(|a| a.len() == 3).map(|a| [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0)]).unwrap_or([0.0; 3]);
	let placed_yaw = placement.and_then(|p| p.get("yaw")).and_then(Value::as_finite).unwrap_or(0.0);
	Ok(Take {
		take_id: take.get("takeId").and_then(Value::as_str).map(str::to_string),
		frames: frames as u32,
		scale,
		placed_at,
		placed_yaw,
		rot,
		hips,
		objects,
		kept: take.get("spec").and_then(kept_of),
	})
}

/// The state of a rig row, read from its record (CONTRACT-HUMAN.md 2.3).
fn state_of(doc: &Document, c: &CharacterRecord, look: &Look) -> BodyState {
	if let Err(reason) = rig_figure(doc, c) {
		return BodyState::NotRead(reason);
	}
	let Some(row) = doc.character_value(&c.id) else { return BodyState::NotRead("no row".into()) };
	let take = row.get("motionTake").filter(|v| !v.is_null());
	// the fields a take does not carry: each makes the Studio draw something the take alone does not say
	let mut other = Vec::new();
	if set_field(row, "ikEdits") {
		other.push("IK edits");
	}
	if set_field(row, "pose") {
		other.push("a pose");
	}
	if !c.waypoints.is_empty() {
		other.push("waypoints");
	}
	if c.parent.is_some() {
		other.push("a parent object");
	}
	if c.look.is_some() {
		other.push(if c.look.as_deref() == Some("slab") { "the look \"slab\"" } else { "a look of its own" });
	}
	let Some(take) = take else {
		if other.is_empty() {
			return BodyState::NoTake;
		}
		return BodyState::NotRead(format!("{} and no take: carried, not measured, not drawn", other.join(", ")));
	};
	if take.get("schema").and_then(Value::as_str) != Some(TAKE_SCHEMA) || take.get("rig").and_then(Value::as_str) != Some(RIG_FIGURE_MODEL) {
		return BodyState::NotRead(format!("its take is not a {TAKE_SCHEMA} take of {RIG_FIGURE_MODEL}: carried, not measured, not drawn"));
	}
	if set_field(take, "edit") {
		other.push("a timing edit of its take");
	}
	if set_field(take, "baked") {
		other.push("baked fixes in its take");
	}
	if !other.is_empty() {
		return BodyState::NotRead(format!("{} beside its take: carried, not measured, not drawn", other.join(", ")));
	}
	let decoded = match decode_take(take) {
		Ok(t) => t,
		Err(reason) => return BodyState::NotRead(reason),
	};
	let size = c.scale * look.body;
	if (decoded.scale - size).abs() > SIZE_TOLERANCE {
		return BodyState::NotRead(format!("its take is of a body of size {} and the row stands {}: carried, not measured, not drawn", decoded.scale, math::round_to(size, 6)));
	}
	BodyState::Posed(Box::new(decoded))
}

/// The row's saved take, decoded and checked as codec.js:82-100 decodeRawTrack checks it.
pub fn take_of(doc: &Document, character_id: &str) -> KernelResult<BodyState> {
	let c = doc.characters().into_iter().find(|c| c.id == character_id).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no character {character_id}")))?;
	Ok(state_of(doc, &c, look_of(doc)?))
}

fn body_of(doc: &Document, c: &CharacterRecord, look: &Look) -> Body {
	Body { id: c.id.clone(), size: c.scale * look.body, tint: c.tint.clone(), state: state_of(doc, c, look), at: [c.x, c.y, c.z], yaw: c.rot }
}

/// Every shown rig figure of the active scene (model `x-bot-tpose`, imported ones as `NotRead`), in cast order.
/// Decoded takes are large: a caller keeps the answer for all the frames it reads.
pub fn bodies(doc: &Document) -> KernelResult<Vec<Body>> {
	let look = look_of(doc)?;
	Ok(doc.characters().iter().filter(|c| c.is_rig_model() && !c.hidden).map(|c| body_of(doc, c, look)).collect())
}

/// Where a take carries a point and a turn: from where the row stood when it went in to where the row stands now.
#[derive(Clone, Copy, Debug)]
pub struct Carry {
	pub from: [f64; 3],
	pub to: [f64; 3],
	pub turn: [f64; 4],
}

impl Carry {
	pub fn of(body: &Body, take: &Take) -> Carry {
		Carry { from: take.placed_at, to: body.at, turn: yaw_quat(body.yaw - take.placed_yaw) }
	}
	pub fn point(&self, p: [f64; 3]) -> [f64; 3] {
		add(self.to, q_rotate(self.turn, sub(p, self.from)))
	}
	pub fn quat(&self, q: [f64; 4]) -> [f64; 4] {
		q_mul(self.turn, q)
	}
}

fn posed(body: &Body) -> KernelResult<&Take> {
	match &body.state {
		BodyState::Posed(take) => Ok(take),
		_ => Err(KernelError::new(ErrorCode::NotFound, format!("{}: the document holds no pose of this body", body.id))),
	}
}

/// The body's joints at `frame` (a frame past the take's last holds the last). `NOT_FOUND` for a body that is
/// not `Posed`. The document is not read again: the body holds its take and its row's place.
pub fn pose_at(_doc: &Document, body: &Body, frame: u32) -> KernelResult<Pose> {
	let take = posed(body)?;
	let t = tables()?;
	let k = frame.min(take.frames.saturating_sub(1)) as usize;
	let s = take.scale;
	let carry = Carry::of(body, take);
	let mut world = [[0.0f64; 4]; BONE_COUNT];
	let mut pos = [[0.0f64; 3]; BONE_COUNT];
	for (b, bone) in t.bones.iter().enumerate() {
		let at = (k * BONE_COUNT + b) * 4;
		let local = q_norm([take.rot[at] as f64, take.rot[at + 1] as f64, take.rot[at + 2] as f64, take.rot[at + 3] as f64]);
		match bone.parent {
			None => {
				world[b] = local;
				pos[b] = [take.hips[k * 3] as f64 * s, take.hips[k * 3 + 1] as f64 * s, take.hips[k * 3 + 2] as f64 * s];
			}
			Some(p) => {
				world[b] = q_mul(world[p], local);
				pos[b] = add(pos[p], q_rotate(world[p], times(bone.local_pos, s)));
			}
		}
	}
	let mut joints = [[0.0; 3]; JOINT_COUNT];
	let mut quats = [[0.0; 4]; JOINT_COUNT];
	for (j, joint) in t.joints.iter().enumerate() {
		let b = joint.bone;
		joints[j] = carry.point(pos[b]);
		quats[j] = carry.quat(q_mul(world[b], q_conj(t.bones[b].world_quat)));
	}
	Ok(Pose { joints, quats })
}

/// The look's drawn parts of a posed body at `frame`, each sized by the body's size.
pub fn parts_at(look: &Look, body: &Body, pose: &Pose) -> KernelResult<Vec<PartBox>> {
	let s = body.size;
	Ok(look
		.parts
		.iter()
		.map(|p| {
			let q = pose.quats[p.joint];
			PartBox { name: p.name.clone(), joint: p.joint, centre: add(pose.joints[p.joint], q_rotate(q, times(p.centre, s))), quat: q, half: times(p.half, s) }
		})
		.collect())
}

/// The Hips joint of a posed body at `frame` (the take's Hips place carried to the row: `pose_at`'s first joint,
/// without the other bones); none for a body that is not posed.
pub fn hips_at(body: &Body, frame: u32) -> Option<[f64; 3]> {
	let BodyState::Posed(take) = &body.state else { return None };
	let k = frame.min(take.frames.saturating_sub(1)) as usize;
	let s = take.scale;
	Some(Carry::of(body, take).point([take.hips[k * 3] as f64 * s, take.hips[k * 3 + 1] as f64 * s, take.hips[k * 3 + 2] as f64 * s]))
}

/// The 8 corners of a part box.
pub fn corners(part: &PartBox) -> [[f64; 3]; 8] {
	let mut out = [[0.0; 3]; 8];
	for (i, c) in out.iter_mut().enumerate() {
		let sign = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
		*c = add(part.centre, q_rotate(part.quat, [sign(1) * part.half[0], sign(2) * part.half[1], sign(4) * part.half[2]]));
	}
	out
}

/// The box a body with no take is told and drawn as (CONTRACT-HUMAN.md 2.3 `NoTake`): the look's standing height x
/// the row's scale x the look's body, by the box person's width and depth scaled with it, its underside's middle on
/// the row's place, turned by the row's yaw. A part box named "body" on joint 0.
pub fn no_take_box(look: &Look, body: &Body) -> PartBox {
	let height = math::round_to(look.stands * body.size, 3);
	let k = height / NO_TAKE_BOX[1];
	let half = [NO_TAKE_BOX[0] * k / 2.0, height / 2.0, NO_TAKE_BOX[2] * k / 2.0];
	PartBox { name: "body".into(), joint: 0, centre: [body.at[0], body.at[1] + height / 2.0, body.at[2]], quat: yaw_quat(body.yaw), half }
}

/// The world box round a set of part boxes.
pub fn aabb_of(parts: &[PartBox]) -> Aabb {
	let mut min = [f64::INFINITY; 3];
	let mut max = [f64::NEG_INFINITY; 3];
	for p in parts {
		for c in corners(p) {
			for k in 0..3 {
				min[k] = min[k].min(c[k]);
				max[k] = max[k].max(c[k]);
			}
		}
	}
	Aabb { min, max }
}

/// The part boxes a body fills at `frame`: its drawn parts when posed, its one box with no take; `NOT_FOUND` for a
/// body the kernel does not read.
pub fn boxes_at(doc: &Document, body: &Body, frame: u32) -> KernelResult<Vec<PartBox>> {
	let look = look_of(doc)?;
	match &body.state {
		BodyState::Posed(_) => parts_at(look, body, &pose_at(doc, body, frame)?),
		BodyState::NoTake => Ok(vec![no_take_box(look, body)]),
		BodyState::NotRead(reason) => Err(KernelError::new(ErrorCode::NotFound, format!("{}: {reason}", body.id))),
	}
}

/// The world box round the drawn parts of a body at `frame`; for a body with no take the box it is told as
/// (CONTRACT-HUMAN.md 2.3: the look's standing height by the box person's width and depth, at the row's place).
pub fn bounds_at(doc: &Document, body: &Body, frame: u32) -> KernelResult<Aabb> {
	Ok(aabb_of(&boxes_at(doc, body, frame)?))
}

/// The lowest point of the two feet (toe tip and sole of each) and the lowest joint of a posed body, metres over the
/// floor (src/lowvis/pi/measure.mjs:65, :75-76): (foot, joint).
pub fn lowest_at(body: &Body, pose: &Pose) -> KernelResult<(f64, f64)> {
	let t = tables()?;
	let mut foot = f64::INFINITY;
	for name in ["LeftFoot", "RightFoot"] {
		let j = t.joint(name).ok_or_else(|| bad_data(name))?;
		for o in [t.toe, t.sole] {
			let d = q_rotate(pose.quats[j], o);
			foot = foot.min(pose.joints[j][1] + d[1] * body.size);
		}
	}
	let joint = pose.joints.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
	Ok((foot, joint))
}

/// Where the takes of `bodies` put object `object_id` at `frame`; none when no take moves or hides it. The first
/// posed body in cast order whose take has a track of the object answers (an object one take moves). An object
/// track is in the world as the take holds it: the Studio draws it there (src/object-travel.js:73 trackMatrix) and
/// only the body goes with a row that was moved after its take (the rig root holds the row's place), so nothing
/// is carried here.
pub fn object_pose_at(bodies: &[Body], object_id: &str, frame: u32) -> KernelResult<Option<ObjectPose>> {
	for body in bodies {
		let BodyState::Posed(take) = &body.state else { continue };
		let Some(track) = take.objects.iter().find(|o| o.object_id == object_id) else { continue };
		let k = frame.min(take.frames.saturating_sub(1)) as usize;
		let shown = track.vis.as_ref().map(|v| v[k] != 0).unwrap_or(true);
		let (pivot, quat) = match (&track.pos, &track.quat) {
			(Some(p), Some(q)) => {
				let at = [p[k * 3] as f64, p[k * 3 + 1] as f64, p[k * 3 + 2] as f64];
				let turn = [q[k * 4] as f64, q[k * 4 + 1] as f64, q[k * 4 + 2] as f64, q[k * 4 + 3] as f64];
				(Some(at), Some(turn))
			}
			_ => (None, None),
		};
		return Ok(Some(ObjectPose { pivot, quat, shown }));
	}
	Ok(None)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_embedded_tables_are_the_generated_json() {
		let data = cc_doc::json::parse(BODY_DATA).expect("body-data.json is JSON");
		assert_eq!(data.path(&["rig", "bones"]).and_then(Value::as_arr).map(|b| b.len()), Some(BONE_COUNT));
		assert_eq!(data.get("joints").and_then(Value::as_arr).map(|j| j.len()), Some(JOINT_COUNT));
		assert_eq!(data.path(&["rig", "model"]).and_then(Value::as_str), Some(RIG_FIGURE_MODEL));
		assert!(data.path(&["looks", "cube", "parts"]).and_then(Value::as_arr).is_some_and(|p| !p.is_empty()));
		let t = tables().unwrap();
		assert_eq!((t.bones.len(), t.joints.len(), t.looks.len()), (BONE_COUNT, JOINT_COUNT, 2));
		assert_eq!(t.look("cube").map(|l| l.body), Some(0.943));
	}

	#[test]
	fn base64_reads_as_the_codec_writes_it() {
		// 1.0f32 and -2.5f32, little-endian
		assert_eq!(decode_floats("AACAPwAAIMA=", 2, "x").unwrap(), vec![1.0, -2.5]);
		assert_eq!(decode_floats("AACAPwAAIMA", 2, "x").unwrap_err().code, ErrorCode::InvalidDocument);
		assert_eq!(decode_floats("AACAPwAAIMA=", 3, "x").unwrap_err().code, ErrorCode::InvalidDocument);
		assert_eq!(decode_bytes("AQA=", "v").unwrap(), vec![1, 0]);
		assert_eq!(decode_floats("AADAfw==", 1, "x").unwrap_err().code, ErrorCode::InvalidDocument, "NaN is refused");
	}

	#[test]
	fn a_quaternion_turns_as_rig17_turns() {
		let q = yaw_quat(90.0);
		let v = q_rotate(q, [0.0, 0.0, 1.0]);
		assert!((v[0] - 1.0).abs() < 1e-12 && v[2].abs() < 1e-12, "yaw 90 turns +z to +x: {v:?}");
	}
}
