//! What a skill reads from the rest of src/motion3 (no JS twin of its own: the JS skills import these functions from
//! the modules named below). The skills port calls them through `Host`, one method per JS function or table it imports,
//! with the JS's own name and meaning; the v3 port of those modules (the compiler, the schema, the fixes, the scene and
//! object reads, QA's geometry, the free flights and the body) answers it. The skill's context (index.js expandUse's
//! `ctx`) is `Ctx`.
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};
use std::cell::RefCell;

/// The functions and tables of src/motion3 the skills import, by module.
pub trait Host {
	// compiler/walk.js
	/// `stateAt(keys, f)`: every key's set at or before frame f, assigned in frame order.
	fn state_at(&self, keys: &[Value], f: f64) -> Value;
	/// `walk(gen, keys, sk, tag)`: the walk generator's keys from the pose the keys leave at gen.f0.
	fn walk(&self, gen: &Value, keys: &[Value], sk: &Skeleton, tag: &str) -> Result<Vec<Value>, String>;
	// compiler/walk-pelvis.js
	/// `pivot(ball, h, fp, foot)`: the ankle of a foot at heading h pitched fp degrees about its ball.
	fn pivot(&self, ball: V, h: f64, fp: f64, foot: V) -> V;
	// compiler/pose.js
	/// `tiltFrame(yaw, pitch, roll)?.R`: the frame a pose reads poles in past the tilt threshold, or None nearer upright.
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3>;
	/// `pose(sk, c).s`: the world state of channel values c.
	fn pose(&self, sk: &Skeleton, c: &Value) -> State;
	// compiler/limbs.js
	/// `palmPoint(sk, side, grasp)`: the palm's own point of a grasp that presses a face.
	fn palm_point(&self, sk: &Skeleton, side: &str, grasp: &str) -> Value;
	/// `fingers(sk, s, side, {})`: the hand of `side` posed relaxed in state s.
	fn fingers_relaxed(&self, sk: &Skeleton, s: &mut State, side: &str);
	// compiler/vocab.js
	/// `didYouMean(name, options)`: " (did you mean x?)" or "".
	fn did_you_mean(&self, name: &str, options: &[String]) -> String;
	/// `suggestField(name, fields)`.
	fn suggest_field(&self, name: &str, fields: &[String]) -> String;
	/// `fmt(v)`: JSON.stringify(v)?.slice(0, 60) (None: the JS's undefined).
	fn fmt(&self, v: Option<&Value>) -> String;
	/// `FINGER_PRESETS`.
	fn finger_presets(&self) -> Vec<String>;
	/// `GRASP_FINGERS[grasp]`.
	fn grasp_fingers(&self, grasp: &str) -> Option<String>;
	/// `GRASP_POINTS[grasp]`.
	fn grasp_points(&self, grasp: &str) -> Option<V>;
	/// `PALM_GRASPS.has(grasp)`.
	fn palm_grasp(&self, grasp: &str) -> bool;
	// schema/fields.js, schema/types.js
	/// `USE_FIELDS`.
	fn use_fields(&self) -> Vec<String>;
	/// `WALK_FIELDS`.
	fn walk_fields(&self) -> Vec<String>;
	/// `WALK_TYPES[field]`.
	fn walk_type(&self, field: &str) -> Value;
	// fix/index.js
	/// `fixOptions(fix).stance`.
	fn fix_stance(&self, fix: Option<&Value>) -> Value;
	// use-shape.js
	/// `repairLine(at, skill)`.
	fn repair_line(&self, at: &str, skill: Option<&str>) -> String;
	// search.js
	/// `findParams(spec)`: each open parameter's path (keys and indexes) and its upper bound.
	fn find_params(&self, spec: &Value) -> Vec<(Vec<Value>, Value)>;
	// sockets.js
	/// `bottomPoints(pose, half)`.
	fn bottom_points(&self, pos: V, r: &M3, half: V) -> Vec<V>;
	/// `gapUnder(scene, own, pts, scene.objects).on === null`: nothing under the points but the floor.
	fn on_floor(&self, scene: &Value, own: &[String], pts: &[V]) -> bool;
	// object-pose.js
	/// `partsOf(scene, id)`.
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String>;
	// people.js
	/// `personJoint(scene, id, bone, f)`.
	fn person_joint(&self, scene: &Value, id: &str, bone: &str, f: f64) -> Option<V>;
	// qa/geometry.js
	/// `sdBox(p, box)`.
	fn sd_box(&self, p: V, b: &Value) -> f64;
	// free-motion.js
	/// `freePoseAt(flight, id, f)?.pos`.
	fn free_pose_at(&self, flight: &Value, id: &str, f: f64) -> Option<V>;
	/// `G`.
	fn gravity(&self) -> f64;
	// mass.js
	/// `massOf(spec, scene, id)`.
	fn mass_of(&self, spec: &Value, scene: &Value, id: &str) -> f64;
	// scene.js
	/// `groupsOf(scene)[id]` is set.
	fn is_group(&self, scene: &Value, id: &str) -> bool;
	// body.js
	/// `wristBody(sk)` and `keepOut(skin.body, sk, s, p, HAND_CLEAR, skin.skip)`: p kept HAND_CLEAR off the skin, or p
	/// as it is for a rig with no skin.
	fn keep_out_hand(&self, sk: &Skeleton, s: &State, p: V) -> V;
}

/// correct.js fitWalks' fit: walkTo fits its own args (adjust) or refuses into `refusals`.
#[derive(Clone, Debug, Default)]
pub struct Fit {
	pub refusals: Vec<String>,
	/// The walks correct.js keeps on to (their use index).
	pub no_stop: Option<Vec<usize>>,
	/// The walks that stopped before a body (their use index).
	pub stopped: Option<Vec<usize>>,
	/// `stretch === true`: a frames "auto" spec where a walk may end later.
	pub stretch: bool,
	pub last: Option<f64>,
	pub busy: Vec<f64>,
}

/// index.js expandUse's `ctx` for one skill.
pub struct Ctx<'a> {
	pub host: &'a dyn Host,
	pub sk: &'a Skeleton,
	/// The motion scene (scene.js motionScene): { objects, others, groups }.
	pub scene: &'a Value,
	pub frames: f64,
	pub fps: f64,
	pub auto: bool,
	pub fit: Option<&'a RefCell<Fit>>,
	pub props: Value,
	/// `ctx.self`: the self fixes are on.
	pub self_fix: bool,
	pub f0: f64,
	pub args: Value,
	pub tag: String,
	pub keys: Vec<Value>,
	pub uses: Vec<Value>,
	pub index: usize,
	/// fixOptions(spec.fix).stance
	pub place: Value,
	pub state: Value,
	pub anchors: Value,
	pub objects: Value,
	/// reachGrip's reach view (`rc.until`).
	pub until: Option<f64>,
}

impl Ctx<'_> {
	/// `ctx.args[name]`.
	pub fn arg(&self, name: &str) -> Option<&Value> {
		self.args.get(name)
	}
	/// `ctx.state[name]`.
	pub fn st(&self, name: &str) -> Option<&Value> {
		self.state.get(name)
	}
	/// `ctx.sk.index[name]`'s rest world position.
	pub fn rest(&self, name: &str) -> V {
		self.sk.idx(name).map(|i| self.sk.rest_world_pos[i]).unwrap_or([f64::NAN; 3])
	}
	/// `ctx.scene?.objects?.[id]`.
	pub fn object(&self, id: &str) -> Option<&Value> {
		self.scene.get("objects").and_then(|o| o.get(id))
	}
}
