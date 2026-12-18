//! The types the pose group's modules share (the map's file: read only for the lanes; a lane that needs a field more
//! names it in its handoff and keeps it in its own module meanwhile). Conventions follow three.js as the JS does:
//! column-major 4x4 matrices, quaternions [x, y, z, w], +y up, metres; JS Map and Set order is insertion order, so
//! maps here are Vecs of pairs in that order.
use cc_doc::json::Value;

/// three.js math in three.js's order of operations: use `cc_view::scene::three_object` (Vector3, Quaternion, Euler,
/// Matrix4 compose and decompose, Object3D world matrices); add there only through the join.
pub use cc_view::scene::three_object::{M4, Q, V3};
/// A saved take as the Studio installs it (decoded raw track, placed): cc-view's.
pub use cc_view::scene::character_playback::Take;

/// What a three.js node of a rig is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
	Group,
	Bone,
	Mesh,
	SkinnedMesh,
	Other,
}

/// A skinned or plain mesh's data the IK measures read (motion/ik.js measureContactRadii, measureContactHeights):
/// positions, skin indices and weights per vertex, the bind matrix, the skeleton's bones (node indices of the rig)
/// and their inverses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
	pub position: Vec<f32>,
	pub skin_index: Vec<f32>,
	pub skin_weight: Vec<f32>,
	pub index: Vec<u32>,
	pub bind_matrix: Option<M4>,
	pub bones: Vec<usize>,
	pub bone_inverses: Vec<M4>,
}

/// One node of a rig's scene graph.
#[derive(Clone, Debug, PartialEq)]
pub struct RigNode {
	pub name: String,
	pub kind: NodeKind,
	pub parent: Option<usize>,
	pub children: Vec<usize>,
	pub position: V3,
	pub quaternion: Q,
	pub scale: V3,
	pub visible: bool,
	pub mesh: Option<MeshData>,
}

/// A character's rig as the Studio holds it (rig-model.js buildRigModel: a three.js Object3D tree, the root group in
/// centimetres, its bones from the rig JSON and the two skinned meshes Figure_Surface and Figure_Joints cut from the
/// look), node 0 the root. cc-view's `scene::rig_model::RigModel` holds the bones only (it draws no skin); the IK
/// measures read the skin, so this rig carries it. `world` is matrixWorld as updateMatrixWorld leaves it (parent x local); `parent_world` is the root's
/// parent's world (the stage group the character stands in). `pose_bind` is userData.poseBind of poses.js
/// primeBindPose: each bone's bind local position and quaternion.
#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
	pub model: String,
	pub nodes: Vec<RigNode>,
	pub parent_world: M4,
	pub world: Vec<M4>,
	pub pose_bind: Option<Vec<(usize, V3, Q)>>,
}

pub use cc_view::scene::three_object::IDENTITY;

/// An IK track key (motion/ik-key-json.js, domains/motion/motion-intent-codec.js): chain quaternions or an FK
/// joint's, a target or a hips position, the raw clip rotations under a delta key (baseQ, basePos), chain positions,
/// and the optional fields in the order the codec writes them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackKey {
	pub q: Option<Vec<Q>>,
	pub p: Option<V3>,
	pub base_q: Option<Vec<Q>>,
	pub base_pos: Option<V3>,
	pub chain_p: Option<Vec<V3>>,
	pub keep_translations: bool,
	pub correction_range: Option<(f64, f64)>,
	pub blend: Option<f64>,
	pub pin: Option<String>,
	/// A physics fix's tag (fix-keys.js), kept as written.
	pub fix: Option<Value>,
}

/// ikState.keys: frame -> (track -> key), each map in insertion order.
pub type IkKeys = Vec<(f64, Vec<(String, TrackKey)>)>;

/// A range pin (motion/range-pin.js normalizeRangePin).
#[derive(Clone, Debug, PartialEq)]
pub struct RangePin {
	pub id: String,
	pub track: String,
	pub start_frame: f64,
	pub end_frame: f64,
	pub blend: f64,
	/// "limb", "body", or absent (a legacy limb bake).
	pub reach: Option<String>,
	pub target: PinTarget,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PinTarget {
	World { position: V3 },
	Object { object_id: String, local: V3 },
}

/// One IK chain of a rig (motion/ik.js resolveIkRig): root, mid and effector bones (rig node indices), segment
/// lengths, bind positions, the pole used only for a straight chain, and the rig's contact measures.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
	pub track: String,
	pub bones: [usize; 3],
	pub lengths: [f64; 2],
	pub bind_positions: [V3; 3],
	pub pole_local: V3,
	pub contact_radii: Vec<(String, f64)>,
	pub contact_heights: Vec<(String, f64)>,
}

/// One FK swing joint (motion/ik.js FK_TRACKS resolved): the bone, the child that sets the swing direction, and
/// the bind local position.
#[derive(Clone, Debug, PartialEq)]
pub struct FkJoint {
	pub track: String,
	pub bone: usize,
	pub child: Option<usize>,
	pub bind_pos: V3,
}

/// resolveIkRig's answer: the four chains and the FK joints in track order, the fingers, the contact measures.
#[derive(Clone, Debug, PartialEq)]
pub struct IkRig {
	pub chains: Vec<Chain>,
	pub fk_joints: Vec<FkJoint>,
	/// resolveFingers (motion/fingers.js), kept as the JS value until its lane types it.
	pub fingers: Value,
	pub contact_radii: Vec<(String, f64)>,
	pub contact_heights: Vec<(String, f64)>,
}

/// The editor's IK state (motion/ik.js createIkState and what the motion domain adds): keys, the tracks keyed,
/// targets and plants by track, range pins and their residuals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IkState {
	pub keys: IkKeys,
	pub tracked: Vec<String>,
	pub targets: Vec<(String, V3)>,
	pub plants: Vec<(String, V3)>,
	pub pins: Vec<(String, RangePin)>,
	pub pin_residuals: Vec<(String, Vec<Value>)>,
}

/// A character's motion layer as the motion domain keeps it and a project saves it (domains/motion.js,
/// scenes.js ikEdits, take-source.js): the take descriptors, the encoded keys, pins and residuals, the edits
/// committed this session. The take descriptors and committed edits are kept as their JS values.
#[derive(Clone, Debug, PartialEq)]
pub struct MotionLayer {
	pub id: String,
	pub take: Option<Value>,
	pub full_take: Option<Value>,
	pub ik_keys: Value,
	pub ik_pins: Value,
	pub ik_pin_residuals: Value,
	pub committed_ik_edits: Value,
}
