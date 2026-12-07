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
//! Contract skeleton: types and signatures are fixed; a body answers `NOT_BUILT` until the body lane writes it.

use cc_doc::model::{CharacterRecord, Document};
use cc_doc::probe::Aabb;
use cc_doc::{KernelError, KernelResult, Value};

/// The model id of the rig figure (src/scenes.js:45 NEW_CHARACTER_MODEL, src/lowvis/studio/take.js:10 TRACK_RIG).
pub const RIG_FIGURE_MODEL: &str = "x-bot-tpose";
/// The 17 joints of the lowvis figure (src/lowvis/rig17.js), in clip order.
pub const JOINT_COUNT: usize = 17;
/// The bones of the rig a raw track holds a turn for (src/motion3/rigs/x-bot-tpose.json).
pub const BONE_COUNT: usize = 65;
/// The schema names of a saved take the kernel reads (src/domains/motion/take-source.js:19-20,
/// src/motion-v4/track/codec.js:9).
pub const TAKE_SCHEMA: &str = "cozyclay.take.v3";
pub const SPEC_SCHEMA: &str = "cozyclay.motion-spec.v1";
pub const RAW_TRACK_SCHEMA: &str = "cozyclay.raw-track.v1";
/// The tables this crate embeds (rig, joints, tips, toe, sole, looks): written by fixtures-human/generate.mjs.
pub const BODY_DATA: &str = include_str!("../data/body-data.json");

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

/// A look: the body it stands for and its drawn parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
	pub name: String,
	/// The look's body as a share of the rig's own (src/lowvis/studio/figure.js:18 BODY; 1 for a look without one).
	pub body: f64,
	/// How tall the look stands at cast scale 1, metres (figure.js:65 standingHeight).
	pub stands: f64,
	pub parts: Vec<LookPart>,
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

/// The tables, parsed once from `BODY_DATA`.
pub fn tables() -> KernelResult<&'static Tables> {
	Err(KernelError::not_built("cc_body::tables"))
}

/// The look a document's rig figures are measured and drawn in: the one whose body the stage's `figureBody`
/// names (src/scenes.js:262-277; absent: the rig's own body, the block look), else the default look.
pub fn look_of(_doc: &Document) -> KernelResult<&'static Look> {
	Err(KernelError::not_built("cc_body::look_of"))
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

/// Whether a cast row is a rig figure the kernel reads: model `x-bot-tpose` and no imported rig. The text of an
/// `Err` is the reason told for a row it does not read (an imported rig, another model).
pub fn rig_figure(_doc: &Document, _character: &CharacterRecord) -> Result<(), String> {
	Err("cc_body::rig_figure is not built yet".to_string())
}

/// `count` little-endian Float32 numbers from base64 (codec.js:60-71); a text of another length or with a number
/// that is not finite is `INVALID_DOCUMENT`.
pub fn decode_floats(_base64: &str, _count: usize, _what: &str) -> KernelResult<Vec<f32>> {
	Err(KernelError::not_built("cc_body::decode_floats"))
}

/// The row's saved take, decoded and checked as codec.js:82-100 decodeRawTrack checks it.
pub fn take_of(_doc: &Document, _character_id: &str) -> KernelResult<BodyState> {
	Err(KernelError::not_built("cc_body::take_of"))
}

/// Every shown rig figure of the active scene, in cast order. Decoded takes are large: a caller keeps the answer
/// for all the frames it reads.
pub fn bodies(_doc: &Document) -> KernelResult<Vec<Body>> {
	Err(KernelError::not_built("cc_body::bodies"))
}

/// The body's joints at `frame` (a frame past the take's last holds the last). `NOT_FOUND` for a body that is
/// not `Posed`.
pub fn pose_at(_doc: &Document, _body: &Body, _frame: u32) -> KernelResult<Pose> {
	Err(KernelError::not_built("cc_body::pose_at"))
}

/// The look's drawn parts of a posed body at `frame`, each sized by the body's size.
pub fn parts_at(_look: &Look, _body: &Body, _pose: &Pose) -> KernelResult<Vec<PartBox>> {
	Err(KernelError::not_built("cc_body::parts_at"))
}

/// The world box round the drawn parts of a body at `frame`; for a body with no take the box it is told as
/// (CONTRACT-HUMAN.md 2.3: the look's standing height by the box person's width and depth, at the row's place).
pub fn bounds_at(_doc: &Document, _body: &Body, _frame: u32) -> KernelResult<Aabb> {
	Err(KernelError::not_built("cc_body::bounds_at"))
}

/// The lowest point of each foot (toe tip and sole) and the lowest joint of a posed body, metres over the floor
/// (src/lowvis/pi/measure.mjs:65, :75-76).
pub fn lowest_at(_body: &Body, _pose: &Pose) -> KernelResult<(f64, f64)> {
	Err(KernelError::not_built("cc_body::lowest_at"))
}

/// Where the takes of `bodies` put object `object_id` at `frame`; none when no take moves or hides it.
pub fn object_pose_at(_bodies: &[Body], _object_id: &str, _frame: u32) -> KernelResult<Option<ObjectPose>> {
	Err(KernelError::not_built("cc_body::object_pose_at"))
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
	}

	#[test]
	fn a_body_not_written_answers_not_built() {
		assert_eq!(tables().unwrap_err().code, cc_doc::ErrorCode::NotBuilt);
		assert_eq!(decode_floats("", 0, "rot").unwrap_err().code, cc_doc::ErrorCode::NotBuilt);
	}
}
