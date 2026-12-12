//! The engine's working state: the objects engine.js and its modules pass among themselves and add fields to as they
//! go. Written by native/kernel/tools/oracle/stubs.mjs from the module traces: every field that a traced call of any
//! module read or wrote, typed by the values seen (JsVal where they differ in kind). Every field is an Option: None is
//! a field the JS object does not have (or has as undefined); a field seen holding null is Option<T> too, null being
//! None, and keeps the JS's own null where that differs (JsVal). A field a port finds missing goes into `more` and
//! is named to the join, which adds it here (no lane changes this file).
//! A field the traces never saw read or written is not listed; the JS sets some fields only on frames the traces did
//! not sample.
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::{Q, V3};
use crate::types::Obj;

/// A character as engine.js builds it (`c`): its body frames, keys, the pose of the frame before and this one, and what the modules keep on it between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Char {
	/// `U` (seen: Upper)
	pub u: Option<Upper>,
	/// `at` (seen: nums)
	pub at: Option<Vec<f64>>,
	/// `bal` (seen: bool)
	pub bal: Option<bool>,
	/// `body` (seen: Body)
	pub body: Option<crate::js::Shared<Vec<Body>>>,
	/// `bodyNow` (seen: Body)
	pub body_now: Option<Body>,
	/// `cur` (seen: obj)
	pub cur: Option<JsVal>,
	/// `events` (seen: arr empty)
	pub events: Option<JsVal>,
	/// `facing` (seen: num)
	pub facing: Option<f64>,
	/// `feetPrev` (seen: Foot)
	pub feet_prev: Option<Vec<Foot>>,
	/// `gripHand` (seen: num)
	pub grip_hand: Option<f64>,
	/// `gripTurn` (seen: arr q4s)
	pub grip_turn: Option<JsVal>,
	/// `handAt` (seen: v3s)
	pub hand_at: Option<Vec<V3>>,
	/// `handVel` (seen: null v3s)
	pub hand_vel: Option<Option<Vec<V3>>>,
	/// `heading` (seen: num)
	pub heading: Option<f64>,
	/// `held` (seen: obj)
	pub held: Option<JsVal>,
	/// `id` (seen: str)
	pub id: Option<String>,
	/// `joined` (seen: arr)
	pub joined: Option<JsVal>,
	/// Character snapshots share the key lists until a pass edits one.
	pub keys: Option<crate::js::Shared<Obj<Vec<Key>>>>,
	/// `last` (seen: obj)
	pub last: Option<JsVal>,
	/// `last2` (seen: obj)
	pub last2: Option<JsVal>,
	/// `lineEvents` (seen: arr)
	pub line_events: Option<JsVal>,
	/// `nearBy` (seen: obj)
	pub near_by: Option<JsVal>,
	/// `out` (seen: obj)
	pub out: Option<JsVal>,
	/// `palmLog` (seen: arr)
	pub palm_log: Option<JsVal>,
	/// `palmed` (seen: arr)
	pub palmed: Option<JsVal>,
	/// `palms` (seen: arr)
	pub palms: Option<JsVal>,
	/// `pose` (seen: Pose)
	pub pose: Option<Pose>,
	/// `poseNow` (seen: Pose)
	pub pose_now: Option<Pose>,
	/// `prevB` (seen: Body)
	pub prev_b: Option<Body>,
	/// `rest` (seen: bools)
	pub rest: Option<Vec<bool>>,
	/// `restNext` (seen: bools)
	pub rest_next: Option<Vec<bool>>,
	/// `s` (seen: num)
	pub s: Option<f64>,
	/// `scale` (seen: num)
	pub scale: Option<f64>,
	/// `snap` (seen: obj)
	pub snap: Option<JsVal>,
	/// `snapF` (seen: num)
	pub snap_f: Option<f64>,
	/// `solved` (seen: Pose)
	pub solved: Option<Pose>,
	/// `solvedF` (seen: num)
	pub solved_f: Option<f64>,
	/// `spot` (seen: arr null v3s)
	pub spot: Option<JsVal>,
	/// `spun` (seen: num)
	pub spun: Option<f64>,
	/// `swung` (seen: arr)
	pub swung: Option<JsVal>,
	/// `tilt` (seen: null obj)
	pub tilt: Option<JsVal>,
	/// `tint` (seen: str)
	pub tint: Option<String>,
	/// `touchD` (seen: arr null q4s)
	pub touch_d: Option<JsVal>,
	/// `touches` (seen: map)
	pub touches: Option<JsVal>,
	/// `travels` (seen: arr empty)
	pub travels: Option<JsVal>,
	/// `up` (seen: nums)
	pub up: Option<Vec<f64>>,
	/// `world` (seen: Pose)
	pub world: Option<Pose>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A body frame (`B`, solve.js): the Hips place, the pelvis turn, the heading, the feet and the rest hands, and the marks the body layer puts on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Body {
	/// `air` (seen: obj)
	pub air: Option<JsVal>,
	/// `feet` (seen: Foot)
	pub feet: Option<Vec<Foot>>,
	/// `hands` (seen: v3s)
	pub hands: Option<Vec<V3>>,
	/// `lean` (seen: num)
	pub lean: Option<f64>,
	/// `p` (seen: arr v3)
	pub p: Option<JsVal>,
	/// `q` (seen: q4)
	pub q: Option<Q>,
	/// `reach` (seen: obj)
	pub reach: Option<JsVal>,
	/// `roll` (seen: num)
	pub roll: Option<f64>,
	/// `rollChest` (seen: num)
	pub roll_chest: Option<f64>,
	/// `swingZ` (seen: nums)
	pub swing_z: Option<Vec<f64>>,
	/// `twist` (seen: num)
	pub twist: Option<f64>,
	/// `yaw` (seen: num)
	pub yaw: Option<f64>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A foot of a body frame (`B.feet[i]`): the ankle place, its turn, planted, the floor under it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foot {
	/// `a` (seen: arr v3)
	pub a: Option<JsVal>,
	/// `done` (seen: bool)
	pub done: Option<bool>,
	/// `floor` (seen: num)
	pub floor: Option<f64>,
	/// `key` (seen: num)
	pub key: Option<f64>,
	/// `planted` (seen: bool)
	pub planted: Option<bool>,
	/// `q` (seen: q4)
	pub q: Option<Q>,
	/// `self` (seen: obj)
	pub self_: Option<JsVal>,
	/// `to` (seen: v3)
	pub to: Option<V3>,
	/// `w` (seen: num)
	pub w: Option<f64>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// The upper-body overrides of a frame (`U`, solve.js): the hands, feet, trunk angles, look, and what the solve is told.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Upper {
	/// `asked` (seen: arr empty)
	pub asked: Option<JsVal>,
	/// `assist` (seen: obj)
	pub assist: Option<JsVal>,
	/// `bow` (seen: num)
	pub bow: Option<f64>,
	/// `feet` (seen: FootU)
	pub feet: Option<Vec<Option<FootU>>>,
	/// `frames` (seen: num)
	pub frames: Option<f64>,
	/// `hands` (seen: HandU)
	pub hands: Option<Vec<HandU>>,
	/// `hip` (seen: v3)
	pub hip: Option<V3>,
	/// `hipTurn` (seen: num)
	pub hip_turn: Option<f64>,
	/// `knee` (seen: arr)
	pub knee: Option<JsVal>,
	/// `lean` (seen: num)
	pub lean: Option<f64>,
	/// `load` (seen: obj)
	pub load: Option<JsVal>,
	/// `look` (seen: nums)
	pub look: Option<Vec<f64>>,
	/// `noAssist` (seen: bool)
	pub no_assist: Option<bool>,
	/// `ramp` (seen: arr)
	pub ramp: Option<JsVal>,
	/// `roll` (seen: num)
	pub roll: Option<f64>,
	/// `twist` (seen: num)
	pub twist: Option<f64>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A hand of `U` (`U.hands[i]`): its blend from and to, its weight, and the words that shape it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandU {
	/// `aim` (seen: v3)
	pub aim: Option<V3>,
	/// `aimW` (seen: num)
	pub aim_w: Option<f64>,
	/// `axes` (seen: obj)
	pub axes: Option<JsVal>,
	/// `by` (seen: num)
	pub by: Option<f64>,
	/// `done` (seen: bool)
	pub done: Option<bool>,
	/// `elbow` (seen: obj)
	pub elbow: Option<JsVal>,
	/// `flow` (seen: v3)
	pub flow: Option<V3>,
	/// `from` (seen: null v3)
	pub from: Option<Option<V3>>,
	/// `fromAt` (seen: v3)
	pub from_at: Option<V3>,
	/// `key` (seen: num)
	pub key: Option<f64>,
	/// `lift` (seen: obj)
	pub lift: Option<JsVal>,
	/// `line` (seen: bool)
	pub line: Option<bool>,
	/// `own` (seen: null v3)
	pub own: Option<Option<V3>>,
	/// `ownKey` (seen: num)
	pub own_key: Option<f64>,
	/// `ownPoint` (seen: str)
	pub own_point: Option<String>,
	/// `palm` (seen: obj)
	pub palm: Option<JsVal>,
	/// `prev` (seen: v3)
	pub prev: Option<V3>,
	/// `prop` (seen: str)
	pub prop: Option<String>,
	/// `self` (seen: obj)
	pub self_: Option<JsVal>,
	/// `tk` (seen: obj)
	pub tk: Option<JsVal>,
	/// `to` (seen: null v3)
	pub to: Option<Option<V3>>,
	/// `took` (seen: num)
	pub took: Option<f64>,
	/// `tookWhy` (seen: null obj)
	pub took_why: Option<JsVal>,
	/// `touch` (seen: obj)
	pub touch: Option<JsVal>,
	/// `up` (seen: num)
	pub up: Option<f64>,
	/// `w` (seen: num)
	pub w: Option<f64>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A keyed foot of `U` (`U.feet[i]`, null for a foot the body layer keeps).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FootU {
	/// `a` (seen: v3)
	pub a: Option<V3>,
	/// `done` (seen: bool)
	pub done: Option<bool>,
	/// `floor` (seen: num)
	pub floor: Option<f64>,
	/// `key` (seen: num)
	pub key: Option<f64>,
	/// `planted` (seen: bool)
	pub planted: Option<bool>,
	/// `q` (seen: q4)
	pub q: Option<Q>,
	/// `self` (seen: obj)
	pub self_: Option<JsVal>,
	/// `to` (seen: v3)
	pub to: Option<V3>,
	/// `w` (seen: num)
	pub w: Option<f64>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A key of a character's layer (`c.keys.<field>[i]`): its frame, target, blend and what the engine works out for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Key {
	/// `about` (seen: str v3)
	pub about: Option<JsVal>,
	/// `act` (seen: num)
	pub act: Option<f64>,
	/// `auto` (seen: bool)
	pub auto: Option<bool>,
	/// `by` (seen: num)
	pub by: Option<f64>,
	/// `ease` (seen: str)
	pub ease: Option<String>,
	/// `eased` (seen: bool)
	pub eased: Option<bool>,
	/// `f` (seen: num)
	pub f: Option<f64>,
	/// `fast` (seen: bool)
	pub fast: Option<bool>,
	/// `from` (seen: null num nums obj str v3)
	pub from: Option<JsVal>,
	/// `fromAt` (seen: v3)
	pub from_at: Option<V3>,
	/// `fromD` (seen: null q4)
	pub from_d: Option<Option<Q>>,
	/// `fromW` (seen: num)
	pub from_w: Option<f64>,
	/// `gripped` (seen: num)
	pub gripped: Option<f64>,
	/// `keptUp` (seen: bool)
	pub kept_up: Option<bool>,
	/// `lift` (seen: null obj)
	pub lift: Option<JsVal>,
	/// `m0` (seen: nums v3; a number on a scalar field's key)
	pub m0: Option<JsVal>,
	/// `m1` (seen: nums v3; a number on a scalar field's key)
	pub m1: Option<JsVal>,
	/// `mj` (seen: num)
	pub mj: Option<f64>,
	/// `near` (seen: obj)
	pub near: Option<JsVal>,
	/// `nod` (seen: num)
	pub nod: Option<f64>,
	/// `over` (seen: num)
	pub over: Option<f64>,
	/// `pair` (seen: bool)
	pub pair: Option<bool>,
	/// `place` (seen: obj)
	pub place: Option<JsVal>,
	/// `prop` (seen: str)
	pub prop: Option<String>,
	/// `said` (seen: num)
	pub said: Option<f64>,
	/// `swung` (seen: num)
	pub swung: Option<f64>,
	/// `to` (seen: num nums obj str v3)
	pub to: Option<JsVal>,
	/// `touch` (seen: null obj)
	pub touch: Option<JsVal>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A prop as engine.js keeps it (`props[id]`): its box, its place and turn now, who holds it, its keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prop {
	/// `at0` (seen: obj)
	pub at0: Option<JsVal>,
	/// `at1` (seen: null obj)
	pub at1: Option<JsVal>,
	/// `ball` (seen: bool)
	pub ball: Option<bool>,
	/// `c` (seen: v3)
	pub c: Option<V3>,
	/// `drove` (seen: obj ref)
	pub drove: Option<JsVal>,
	/// `droveAt` (seen: num)
	pub drove_at: Option<f64>,
	/// `end` (seen: obj)
	pub end: Option<JsVal>,
	/// `gq` (seen: null q4)
	pub gq: Option<Option<Q>>,
	/// `grip` (seen: v3)
	pub grip: Option<V3>,
	/// `gripTurn` (seen: q4)
	pub grip_turn: Option<Q>,
	/// `grips` (seen: arr null)
	pub grips: Option<JsVal>,
	/// `h1` (seen: v3)
	pub h1: Option<V3>,
	/// `h2` (seen: v3)
	pub h2: Option<V3>,
	/// `hand` (seen: null num)
	pub hand: Option<Option<f64>>,
	/// `holder` (seen: null str)
	pub holder: Option<Option<String>>,
	/// `hollow` (seen: bool)
	pub hollow: Option<bool>,
	/// `id` (seen: str)
	pub id: Option<String>,
	/// `keys` (seen: PropKey)
	pub keys: Option<Vec<PropKey>>,
	/// `mass` (seen: num)
	pub mass: Option<f64>,
	/// `moves` (seen: bool)
	pub moves: Option<bool>,
	/// `off` (seen: v3)
	pub off: Option<V3>,
	/// `parts` (seen: arr null)
	pub parts: Option<JsVal>,
	/// `point` (seen: str)
	pub point: Option<String>,
	/// `q` (seen: q4)
	pub q: Option<Q>,
	/// `rel` (seen: obj)
	pub rel: Option<JsVal>,
	/// `ride` (seen: null obj ref)
	pub ride: Option<JsVal>,
	/// `rideAt` (seen: num)
	pub ride_at: Option<f64>,
	/// `set` (seen: null str)
	pub set: Option<Option<String>>,
	/// `shownKeys` (seen: PropKey)
	pub shown_keys: Option<Vec<PropKey>>,
	/// `size` (seen: arr v3)
	pub size: Option<JsVal>,
	/// `slide` (seen: bool)
	pub slide: Option<bool>,
	/// `takenAt` (seen: num)
	pub taken_at: Option<f64>,
	/// `took` (seen: obj)
	pub took: Option<JsVal>,
	/// `turn` (seen: num)
	pub turn: Option<f64>,
	/// `vel` (seen: null)
	pub vel: Option<JsVal>,
	/// `yaw` (seen: num)
	pub yaw: Option<f64>,
	/// `yawOff` (seen: num)
	pub yaw_off: Option<f64>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A key of a prop's own layer (`p.keys[i]`, prop-keys.js and ride.js): tip, move, launch, ride, hide, show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PropKey {
	/// `at` (seen: v3)
	pub at: Option<V3>,
	/// `axis` (seen: v3)
	pub axis: Option<V3>,
	/// `bounce` (seen: num)
	pub bounce: Option<f64>,
	/// `c0` (seen: v3)
	pub c0: Option<V3>,
	/// `deg` (seen: num)
	pub deg: Option<f64>,
	/// `ease` (seen: str)
	pub ease: Option<String>,
	/// `entry` (seen: obj)
	pub entry: Option<JsVal>,
	/// `f` (seen: num)
	pub f: Option<f64>,
	/// `friction` (seen: num)
	pub friction: Option<f64>,
	/// `joint` (seen: str)
	pub joint: Option<String>,
	/// `of` (seen: str)
	pub of: Option<String>,
	/// `off` (seen: num)
	pub off: Option<f64>,
	/// `on` (seen: str)
	pub on: Option<String>,
	/// `over` (seen: num)
	pub over: Option<f64>,
	/// `pivot` (seen: v3)
	pub pivot: Option<V3>,
	/// `q0` (seen: q4)
	pub q0: Option<Q>,
	/// `to` (seen: v3)
	pub to: Option<V3>,
	/// `vel` (seen: v3)
	pub vel: Option<V3>,
	/// `verb` (seen: str)
	pub verb: Option<String>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A solved pose (`P`, solve.js): pos and quat of the 17 joints and what the solve reports with them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
	/// `adds` (seen: num)
	pub adds: Option<f64>,
	/// `asked` (seen: arr empty)
	pub asked: Option<JsVal>,
	/// `assist` (seen: obj)
	pub assist: Option<JsVal>,
	/// `knee` (seen: arr)
	pub knee: Option<JsVal>,
	/// `late` (seen: nums)
	pub late: Option<Vec<f64>>,
	/// `lead` (seen: v3s)
	pub lead: Option<Vec<V3>>,
	/// `left` (seen: num)
	pub left: Option<f64>,
	/// `lift` (seen: nums)
	pub lift: Option<Vec<f64>>,
	/// `low` (seen: obj)
	pub low: Option<JsVal>,
	/// `palmed` (seen: bools)
	pub palmed: Option<Vec<bool>>,
	/// `points` (seen: arr v3s)
	pub points: Option<JsVal>,
	/// `pos` (seen: arr v3s)
	pub pos: Option<JsVal>,
	/// `quat` (seen: arr q4s)
	pub quat: Option<JsVal>,
	/// `slow` (seen: arr nums)
	pub slow: Option<JsVal>,
	/// `touchD` (seen: arr q4s)
	pub touch_d: Option<JsVal>,
	/// `touched` (seen: arr)
	pub touched: Option<JsVal>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// The state the body layer walks with (`st`, gait.js and posture.js).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gait {
	/// `feet` (seen: arr)
	pub feet: Option<JsVal>,
	/// `knelt` (seen: obj)
	pub knelt: Option<JsVal>,
	/// `lastB` (seen: obj)
	pub last_b: Option<JsVal>,
	/// `owed` (seen: nums)
	pub owed: Option<Vec<f64>>,
	/// `p` (seen: nums)
	pub p: Option<Vec<f64>>,
	/// `seat` (seen: obj)
	pub seat: Option<JsVal>,
	/// `yaw` (seen: num)
	pub yaw: Option<f64>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A hand's wrist state as hand-turn.js keeps it (`st` of nextWrist).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wrist {
	/// `best` (seen: obj)
	pub best: Option<JsVal>,
	/// `first` (seen: obj)
	pub first: Option<JsVal>,
	/// `n` (seen: num)
	pub n: Option<f64>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

/// A line (`l`, line.js): its points, speeds and fastenings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
	/// `L` (seen: num)
	pub l: Option<f64>,
	/// `N` (seen: num)
	pub n: Option<f64>,
	/// `R` (seen: num)
	pub r: Option<f64>,
	/// `along` (seen: nums)
	pub along: Option<Vec<f64>>,
	/// `anchors` (seen: empty)
	pub anchors: Option<Vec<f64>>,
	/// `events` (seen: empty)
	pub events: Option<Vec<f64>>,
	/// `id` (seen: str)
	pub id: Option<String>,
	/// `keys` (seen: arr)
	pub keys: Option<JsVal>,
	/// `out` (seen: null)
	pub out: Option<JsVal>,
	/// `seg` (seen: num)
	pub seg: Option<f64>,
	/// `shownKeys` (seen: empty)
	pub shown_keys: Option<Vec<f64>>,
	/// `told` (seen: obj)
	pub told: Option<JsVal>,
	/// `v` (seen: f64)
	pub v: Option<JsVal>,
	/// `x` (seen: f64)
	pub x: Option<JsVal>,
	/// Fields not listed above, as the JS holds them.
	pub more: Vec<(String, JsVal)>,
}

// ---- trace conversions (js.rs FromJs / ToJs): a JS object of the traces to the struct and back ----
use crate::js::{FromJs, ToJs};

impl FromJs for Char {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Char::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"U" => s.u = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"at" => s.at = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"bal" => s.bal = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"body" => s.body = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"bodyNow" => s.body_now = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"cur" => s.cur = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"events" => s.events = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"facing" => s.facing = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"feetPrev" => s.feet_prev = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"gripHand" => s.grip_hand = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"gripTurn" => s.grip_turn = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"handAt" => s.hand_at = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"handVel" => s.hand_vel = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"heading" => s.heading = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"held" => s.held = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"id" => s.id = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"joined" => s.joined = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"keys" => s.keys = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"last" => s.last = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"last2" => s.last2 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"lineEvents" => s.line_events = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"nearBy" => s.near_by = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"out" => s.out = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"palmLog" => s.palm_log = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"palmed" => s.palmed = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"palms" => s.palms = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"pose" => s.pose = if x.is_nullish() { None } else { Some(FromJs::from_js(x)) },
					"poseNow" => s.pose_now = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"prevB" => s.prev_b = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"rest" => s.rest = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"restNext" => s.rest_next = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"s" => s.s = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"scale" => s.scale = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"snap" => s.snap = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"snapF" => s.snap_f = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"solved" => s.solved = if x.is_nullish() { None } else { Some(FromJs::from_js(x)) },
					"solvedF" => s.solved_f = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"spot" => s.spot = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"spun" => s.spun = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"swung" => s.swung = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"tilt" => s.tilt = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"tint" => s.tint = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"touchD" => s.touch_d = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"touches" => s.touches = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"travels" => s.travels = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"up" => s.up = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"world" => s.world = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Char {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.u {
			f.push(("U".into(), x.to_js()));
		}
		if let Some(x) = &self.at {
			f.push(("at".into(), x.to_js()));
		}
		if let Some(x) = &self.bal {
			f.push(("bal".into(), x.to_js()));
		}
		if let Some(x) = &self.body {
			f.push(("body".into(), x.to_js()));
		}
		if let Some(x) = &self.body_now {
			f.push(("bodyNow".into(), x.to_js()));
		}
		if let Some(x) = &self.cur {
			f.push(("cur".into(), x.to_js()));
		}
		if let Some(x) = &self.events {
			f.push(("events".into(), x.to_js()));
		}
		if let Some(x) = &self.facing {
			f.push(("facing".into(), x.to_js()));
		}
		if let Some(x) = &self.feet_prev {
			f.push(("feetPrev".into(), x.to_js()));
		}
		if let Some(x) = &self.grip_hand {
			f.push(("gripHand".into(), x.to_js()));
		}
		if let Some(x) = &self.grip_turn {
			f.push(("gripTurn".into(), x.to_js()));
		}
		if let Some(x) = &self.hand_at {
			f.push(("handAt".into(), x.to_js()));
		}
		if let Some(x) = &self.hand_vel {
			f.push(("handVel".into(), x.to_js()));
		}
		if let Some(x) = &self.heading {
			f.push(("heading".into(), x.to_js()));
		}
		if let Some(x) = &self.held {
			f.push(("held".into(), x.to_js()));
		}
		if let Some(x) = &self.id {
			f.push(("id".into(), x.to_js()));
		}
		if let Some(x) = &self.joined {
			f.push(("joined".into(), x.to_js()));
		}
		if let Some(x) = &self.keys {
			f.push(("keys".into(), x.to_js()));
		}
		if let Some(x) = &self.last {
			f.push(("last".into(), x.to_js()));
		}
		if let Some(x) = &self.last2 {
			f.push(("last2".into(), x.to_js()));
		}
		if let Some(x) = &self.line_events {
			f.push(("lineEvents".into(), x.to_js()));
		}
		if let Some(x) = &self.near_by {
			f.push(("nearBy".into(), x.to_js()));
		}
		if let Some(x) = &self.out {
			f.push(("out".into(), x.to_js()));
		}
		if let Some(x) = &self.palm_log {
			f.push(("palmLog".into(), x.to_js()));
		}
		if let Some(x) = &self.palmed {
			f.push(("palmed".into(), x.to_js()));
		}
		if let Some(x) = &self.palms {
			f.push(("palms".into(), x.to_js()));
		}
		if let Some(x) = &self.pose {
			f.push(("pose".into(), x.to_js()));
		}
		if let Some(x) = &self.pose_now {
			f.push(("poseNow".into(), x.to_js()));
		}
		if let Some(x) = &self.prev_b {
			f.push(("prevB".into(), x.to_js()));
		}
		if let Some(x) = &self.rest {
			f.push(("rest".into(), x.to_js()));
		}
		if let Some(x) = &self.rest_next {
			f.push(("restNext".into(), x.to_js()));
		}
		if let Some(x) = &self.s {
			f.push(("s".into(), x.to_js()));
		}
		if let Some(x) = &self.scale {
			f.push(("scale".into(), x.to_js()));
		}
		if let Some(x) = &self.snap {
			f.push(("snap".into(), x.to_js()));
		}
		if let Some(x) = &self.snap_f {
			f.push(("snapF".into(), x.to_js()));
		}
		if let Some(x) = &self.solved {
			f.push(("solved".into(), x.to_js()));
		}
		if let Some(x) = &self.solved_f {
			f.push(("solvedF".into(), x.to_js()));
		}
		if let Some(x) = &self.spot {
			f.push(("spot".into(), x.to_js()));
		}
		if let Some(x) = &self.spun {
			f.push(("spun".into(), x.to_js()));
		}
		if let Some(x) = &self.swung {
			f.push(("swung".into(), x.to_js()));
		}
		if let Some(x) = &self.tilt {
			f.push(("tilt".into(), x.to_js()));
		}
		if let Some(x) = &self.tint {
			f.push(("tint".into(), x.to_js()));
		}
		if let Some(x) = &self.touch_d {
			f.push(("touchD".into(), x.to_js()));
		}
		if let Some(x) = &self.touches {
			f.push(("touches".into(), x.to_js()));
		}
		if let Some(x) = &self.travels {
			f.push(("travels".into(), x.to_js()));
		}
		if let Some(x) = &self.up {
			f.push(("up".into(), x.to_js()));
		}
		if let Some(x) = &self.world {
			f.push(("world".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Body {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Body::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"air" => s.air = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"feet" => s.feet = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"hands" => s.hands = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"lean" => s.lean = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"p" => s.p = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"q" => s.q = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"reach" => s.reach = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"roll" => s.roll = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"rollChest" => s.roll_chest = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"swingZ" => s.swing_z = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"twist" => s.twist = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"yaw" => s.yaw = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Body {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.air {
			f.push(("air".into(), x.to_js()));
		}
		if let Some(x) = &self.feet {
			f.push(("feet".into(), x.to_js()));
		}
		if let Some(x) = &self.hands {
			f.push(("hands".into(), x.to_js()));
		}
		if let Some(x) = &self.lean {
			f.push(("lean".into(), x.to_js()));
		}
		if let Some(x) = &self.p {
			f.push(("p".into(), x.to_js()));
		}
		if let Some(x) = &self.q {
			f.push(("q".into(), x.to_js()));
		}
		if let Some(x) = &self.reach {
			f.push(("reach".into(), x.to_js()));
		}
		if let Some(x) = &self.roll {
			f.push(("roll".into(), x.to_js()));
		}
		if let Some(x) = &self.roll_chest {
			f.push(("rollChest".into(), x.to_js()));
		}
		if let Some(x) = &self.swing_z {
			f.push(("swingZ".into(), x.to_js()));
		}
		if let Some(x) = &self.twist {
			f.push(("twist".into(), x.to_js()));
		}
		if let Some(x) = &self.yaw {
			f.push(("yaw".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Foot {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Foot::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"a" => s.a = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"done" => s.done = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"floor" => s.floor = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"key" => s.key = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"planted" => s.planted = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"q" => s.q = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"self" => s.self_ = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"to" => s.to = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"w" => s.w = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Foot {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.a {
			f.push(("a".into(), x.to_js()));
		}
		if let Some(x) = &self.done {
			f.push(("done".into(), x.to_js()));
		}
		if let Some(x) = &self.floor {
			f.push(("floor".into(), x.to_js()));
		}
		if let Some(x) = &self.key {
			f.push(("key".into(), x.to_js()));
		}
		if let Some(x) = &self.planted {
			f.push(("planted".into(), x.to_js()));
		}
		if let Some(x) = &self.q {
			f.push(("q".into(), x.to_js()));
		}
		if let Some(x) = &self.self_ {
			f.push(("self".into(), x.to_js()));
		}
		if let Some(x) = &self.to {
			f.push(("to".into(), x.to_js()));
		}
		if let Some(x) = &self.w {
			f.push(("w".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Upper {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Upper::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"asked" => s.asked = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"assist" => s.assist = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"bow" => s.bow = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"feet" => s.feet = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"frames" => s.frames = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"hands" => s.hands = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"hip" => s.hip = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"hipTurn" => s.hip_turn = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"knee" => s.knee = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"lean" => s.lean = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"load" => s.load = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"look" => s.look = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"noAssist" => s.no_assist = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"ramp" => s.ramp = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"roll" => s.roll = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"twist" => s.twist = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Upper {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.asked {
			f.push(("asked".into(), x.to_js()));
		}
		if let Some(x) = &self.assist {
			f.push(("assist".into(), x.to_js()));
		}
		if let Some(x) = &self.bow {
			f.push(("bow".into(), x.to_js()));
		}
		if let Some(x) = &self.feet {
			f.push(("feet".into(), x.to_js()));
		}
		if let Some(x) = &self.frames {
			f.push(("frames".into(), x.to_js()));
		}
		if let Some(x) = &self.hands {
			f.push(("hands".into(), x.to_js()));
		}
		if let Some(x) = &self.hip {
			f.push(("hip".into(), x.to_js()));
		}
		if let Some(x) = &self.hip_turn {
			f.push(("hipTurn".into(), x.to_js()));
		}
		if let Some(x) = &self.knee {
			f.push(("knee".into(), x.to_js()));
		}
		if let Some(x) = &self.lean {
			f.push(("lean".into(), x.to_js()));
		}
		if let Some(x) = &self.load {
			f.push(("load".into(), x.to_js()));
		}
		if let Some(x) = &self.look {
			f.push(("look".into(), x.to_js()));
		}
		if let Some(x) = &self.no_assist {
			f.push(("noAssist".into(), x.to_js()));
		}
		if let Some(x) = &self.ramp {
			f.push(("ramp".into(), x.to_js()));
		}
		if let Some(x) = &self.roll {
			f.push(("roll".into(), x.to_js()));
		}
		if let Some(x) = &self.twist {
			f.push(("twist".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for HandU {
	fn from_js(v: &JsVal) -> Self {
		let mut s = HandU::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"aim" => s.aim = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"aimW" => s.aim_w = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"axes" => s.axes = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"by" => s.by = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"done" => s.done = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"elbow" => s.elbow = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"flow" => s.flow = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"from" => s.from = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"fromAt" => s.from_at = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"key" => s.key = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"lift" => s.lift = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"line" => s.line = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"own" => s.own = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"ownKey" => s.own_key = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"ownPoint" => s.own_point = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"palm" => s.palm = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"prev" => s.prev = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"prop" => s.prop = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"self" => s.self_ = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"tk" => s.tk = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"to" => s.to = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"took" => s.took = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"tookWhy" => s.took_why = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"touch" => s.touch = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"up" => s.up = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"w" => s.w = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for HandU {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.aim {
			f.push(("aim".into(), x.to_js()));
		}
		if let Some(x) = &self.aim_w {
			f.push(("aimW".into(), x.to_js()));
		}
		if let Some(x) = &self.axes {
			f.push(("axes".into(), x.to_js()));
		}
		if let Some(x) = &self.by {
			f.push(("by".into(), x.to_js()));
		}
		if let Some(x) = &self.done {
			f.push(("done".into(), x.to_js()));
		}
		if let Some(x) = &self.elbow {
			f.push(("elbow".into(), x.to_js()));
		}
		if let Some(x) = &self.flow {
			f.push(("flow".into(), x.to_js()));
		}
		if let Some(x) = &self.from {
			f.push(("from".into(), x.to_js()));
		}
		if let Some(x) = &self.from_at {
			f.push(("fromAt".into(), x.to_js()));
		}
		if let Some(x) = &self.key {
			f.push(("key".into(), x.to_js()));
		}
		if let Some(x) = &self.lift {
			f.push(("lift".into(), x.to_js()));
		}
		if let Some(x) = &self.line {
			f.push(("line".into(), x.to_js()));
		}
		if let Some(x) = &self.own {
			f.push(("own".into(), x.to_js()));
		}
		if let Some(x) = &self.own_key {
			f.push(("ownKey".into(), x.to_js()));
		}
		if let Some(x) = &self.own_point {
			f.push(("ownPoint".into(), x.to_js()));
		}
		if let Some(x) = &self.palm {
			f.push(("palm".into(), x.to_js()));
		}
		if let Some(x) = &self.prev {
			f.push(("prev".into(), x.to_js()));
		}
		if let Some(x) = &self.prop {
			f.push(("prop".into(), x.to_js()));
		}
		if let Some(x) = &self.self_ {
			f.push(("self".into(), x.to_js()));
		}
		if let Some(x) = &self.tk {
			f.push(("tk".into(), x.to_js()));
		}
		if let Some(x) = &self.to {
			f.push(("to".into(), x.to_js()));
		}
		if let Some(x) = &self.took {
			f.push(("took".into(), x.to_js()));
		}
		if let Some(x) = &self.took_why {
			f.push(("tookWhy".into(), x.to_js()));
		}
		if let Some(x) = &self.touch {
			f.push(("touch".into(), x.to_js()));
		}
		if let Some(x) = &self.up {
			f.push(("up".into(), x.to_js()));
		}
		if let Some(x) = &self.w {
			f.push(("w".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for FootU {
	fn from_js(v: &JsVal) -> Self {
		let mut s = FootU::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"a" => s.a = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"done" => s.done = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"floor" => s.floor = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"key" => s.key = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"planted" => s.planted = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"q" => s.q = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"self" => s.self_ = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"to" => s.to = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"w" => s.w = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for FootU {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.a {
			f.push(("a".into(), x.to_js()));
		}
		if let Some(x) = &self.done {
			f.push(("done".into(), x.to_js()));
		}
		if let Some(x) = &self.floor {
			f.push(("floor".into(), x.to_js()));
		}
		if let Some(x) = &self.key {
			f.push(("key".into(), x.to_js()));
		}
		if let Some(x) = &self.planted {
			f.push(("planted".into(), x.to_js()));
		}
		if let Some(x) = &self.q {
			f.push(("q".into(), x.to_js()));
		}
		if let Some(x) = &self.self_ {
			f.push(("self".into(), x.to_js()));
		}
		if let Some(x) = &self.to {
			f.push(("to".into(), x.to_js()));
		}
		if let Some(x) = &self.w {
			f.push(("w".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Key {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Key::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"about" => s.about = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"act" => s.act = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"auto" => s.auto = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"by" => s.by = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"ease" => s.ease = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"eased" => s.eased = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"f" => s.f = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"fast" => s.fast = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"from" => s.from = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"fromAt" => s.from_at = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"fromD" => s.from_d = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"fromW" => s.from_w = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"gripped" => s.gripped = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"keptUp" => s.kept_up = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"lift" => s.lift = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"m0" => s.m0 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"m1" => s.m1 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"mj" => s.mj = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"near" => s.near = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"nod" => s.nod = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"over" => s.over = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"pair" => s.pair = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"place" => s.place = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"prop" => s.prop = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"said" => s.said = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"swung" => s.swung = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"to" => s.to = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"touch" => s.touch = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Key {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.about {
			f.push(("about".into(), x.to_js()));
		}
		if let Some(x) = &self.act {
			f.push(("act".into(), x.to_js()));
		}
		if let Some(x) = &self.auto {
			f.push(("auto".into(), x.to_js()));
		}
		if let Some(x) = &self.by {
			f.push(("by".into(), x.to_js()));
		}
		if let Some(x) = &self.ease {
			f.push(("ease".into(), x.to_js()));
		}
		if let Some(x) = &self.eased {
			f.push(("eased".into(), x.to_js()));
		}
		if let Some(x) = &self.f {
			f.push(("f".into(), x.to_js()));
		}
		if let Some(x) = &self.fast {
			f.push(("fast".into(), x.to_js()));
		}
		if let Some(x) = &self.from {
			f.push(("from".into(), x.to_js()));
		}
		if let Some(x) = &self.from_at {
			f.push(("fromAt".into(), x.to_js()));
		}
		if let Some(x) = &self.from_d {
			f.push(("fromD".into(), x.to_js()));
		}
		if let Some(x) = &self.from_w {
			f.push(("fromW".into(), x.to_js()));
		}
		if let Some(x) = &self.gripped {
			f.push(("gripped".into(), x.to_js()));
		}
		if let Some(x) = &self.kept_up {
			f.push(("keptUp".into(), x.to_js()));
		}
		if let Some(x) = &self.lift {
			f.push(("lift".into(), x.to_js()));
		}
		if let Some(x) = &self.m0 {
			f.push(("m0".into(), x.to_js()));
		}
		if let Some(x) = &self.m1 {
			f.push(("m1".into(), x.to_js()));
		}
		if let Some(x) = &self.mj {
			f.push(("mj".into(), x.to_js()));
		}
		if let Some(x) = &self.near {
			f.push(("near".into(), x.to_js()));
		}
		if let Some(x) = &self.nod {
			f.push(("nod".into(), x.to_js()));
		}
		if let Some(x) = &self.over {
			f.push(("over".into(), x.to_js()));
		}
		if let Some(x) = &self.pair {
			f.push(("pair".into(), x.to_js()));
		}
		if let Some(x) = &self.place {
			f.push(("place".into(), x.to_js()));
		}
		if let Some(x) = &self.prop {
			f.push(("prop".into(), x.to_js()));
		}
		if let Some(x) = &self.said {
			f.push(("said".into(), x.to_js()));
		}
		if let Some(x) = &self.swung {
			f.push(("swung".into(), x.to_js()));
		}
		if let Some(x) = &self.to {
			f.push(("to".into(), x.to_js()));
		}
		if let Some(x) = &self.touch {
			f.push(("touch".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Prop {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Prop::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"at0" => s.at0 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"at1" => s.at1 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"ball" => s.ball = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"c" => s.c = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"drove" => s.drove = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"droveAt" => s.drove_at = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"end" => s.end = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"gq" => s.gq = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"grip" => s.grip = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"gripTurn" => s.grip_turn = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"grips" => s.grips = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"h1" => s.h1 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"h2" => s.h2 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"hand" => s.hand = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"holder" => s.holder = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"hollow" => s.hollow = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"id" => s.id = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"keys" => s.keys = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"mass" => s.mass = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"moves" => s.moves = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"off" => s.off = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"parts" => s.parts = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"point" => s.point = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"q" => s.q = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"rel" => s.rel = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"ride" => s.ride = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"rideAt" => s.ride_at = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"set" => s.set = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"shownKeys" => s.shown_keys = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"size" => s.size = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"slide" => s.slide = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"takenAt" => s.taken_at = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"took" => s.took = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"turn" => s.turn = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"vel" => s.vel = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"yaw" => s.yaw = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"yawOff" => s.yaw_off = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Prop {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.at0 {
			f.push(("at0".into(), x.to_js()));
		}
		if let Some(x) = &self.at1 {
			f.push(("at1".into(), x.to_js()));
		}
		if let Some(x) = &self.ball {
			f.push(("ball".into(), x.to_js()));
		}
		if let Some(x) = &self.c {
			f.push(("c".into(), x.to_js()));
		}
		if let Some(x) = &self.drove {
			f.push(("drove".into(), x.to_js()));
		}
		if let Some(x) = &self.drove_at {
			f.push(("droveAt".into(), x.to_js()));
		}
		if let Some(x) = &self.end {
			f.push(("end".into(), x.to_js()));
		}
		if let Some(x) = &self.gq {
			f.push(("gq".into(), x.to_js()));
		}
		if let Some(x) = &self.grip {
			f.push(("grip".into(), x.to_js()));
		}
		if let Some(x) = &self.grip_turn {
			f.push(("gripTurn".into(), x.to_js()));
		}
		if let Some(x) = &self.grips {
			f.push(("grips".into(), x.to_js()));
		}
		if let Some(x) = &self.h1 {
			f.push(("h1".into(), x.to_js()));
		}
		if let Some(x) = &self.h2 {
			f.push(("h2".into(), x.to_js()));
		}
		if let Some(x) = &self.hand {
			f.push(("hand".into(), x.to_js()));
		}
		if let Some(x) = &self.holder {
			f.push(("holder".into(), x.to_js()));
		}
		if let Some(x) = &self.hollow {
			f.push(("hollow".into(), x.to_js()));
		}
		if let Some(x) = &self.id {
			f.push(("id".into(), x.to_js()));
		}
		if let Some(x) = &self.keys {
			f.push(("keys".into(), x.to_js()));
		}
		if let Some(x) = &self.mass {
			f.push(("mass".into(), x.to_js()));
		}
		if let Some(x) = &self.moves {
			f.push(("moves".into(), x.to_js()));
		}
		if let Some(x) = &self.off {
			f.push(("off".into(), x.to_js()));
		}
		if let Some(x) = &self.parts {
			f.push(("parts".into(), x.to_js()));
		}
		if let Some(x) = &self.point {
			f.push(("point".into(), x.to_js()));
		}
		if let Some(x) = &self.q {
			f.push(("q".into(), x.to_js()));
		}
		if let Some(x) = &self.rel {
			f.push(("rel".into(), x.to_js()));
		}
		if let Some(x) = &self.ride {
			f.push(("ride".into(), x.to_js()));
		}
		if let Some(x) = &self.ride_at {
			f.push(("rideAt".into(), x.to_js()));
		}
		if let Some(x) = &self.set {
			f.push(("set".into(), x.to_js()));
		}
		if let Some(x) = &self.shown_keys {
			f.push(("shownKeys".into(), x.to_js()));
		}
		if let Some(x) = &self.size {
			f.push(("size".into(), x.to_js()));
		}
		if let Some(x) = &self.slide {
			f.push(("slide".into(), x.to_js()));
		}
		if let Some(x) = &self.taken_at {
			f.push(("takenAt".into(), x.to_js()));
		}
		if let Some(x) = &self.took {
			f.push(("took".into(), x.to_js()));
		}
		if let Some(x) = &self.turn {
			f.push(("turn".into(), x.to_js()));
		}
		if let Some(x) = &self.vel {
			f.push(("vel".into(), x.to_js()));
		}
		if let Some(x) = &self.yaw {
			f.push(("yaw".into(), x.to_js()));
		}
		if let Some(x) = &self.yaw_off {
			f.push(("yawOff".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for PropKey {
	fn from_js(v: &JsVal) -> Self {
		let mut s = PropKey::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"at" => s.at = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"axis" => s.axis = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"bounce" => s.bounce = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"c0" => s.c0 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"deg" => s.deg = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"ease" => s.ease = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"entry" => s.entry = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"f" => s.f = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"friction" => s.friction = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"joint" => s.joint = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"of" => s.of = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"off" => s.off = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"on" => s.on = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"over" => s.over = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"pivot" => s.pivot = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"q0" => s.q0 = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"to" => s.to = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"vel" => s.vel = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"verb" => s.verb = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for PropKey {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.at {
			f.push(("at".into(), x.to_js()));
		}
		if let Some(x) = &self.axis {
			f.push(("axis".into(), x.to_js()));
		}
		if let Some(x) = &self.bounce {
			f.push(("bounce".into(), x.to_js()));
		}
		if let Some(x) = &self.c0 {
			f.push(("c0".into(), x.to_js()));
		}
		if let Some(x) = &self.deg {
			f.push(("deg".into(), x.to_js()));
		}
		if let Some(x) = &self.ease {
			f.push(("ease".into(), x.to_js()));
		}
		if let Some(x) = &self.entry {
			f.push(("entry".into(), x.to_js()));
		}
		if let Some(x) = &self.f {
			f.push(("f".into(), x.to_js()));
		}
		if let Some(x) = &self.friction {
			f.push(("friction".into(), x.to_js()));
		}
		if let Some(x) = &self.joint {
			f.push(("joint".into(), x.to_js()));
		}
		if let Some(x) = &self.of {
			f.push(("of".into(), x.to_js()));
		}
		if let Some(x) = &self.off {
			f.push(("off".into(), x.to_js()));
		}
		if let Some(x) = &self.on {
			f.push(("on".into(), x.to_js()));
		}
		if let Some(x) = &self.over {
			f.push(("over".into(), x.to_js()));
		}
		if let Some(x) = &self.pivot {
			f.push(("pivot".into(), x.to_js()));
		}
		if let Some(x) = &self.q0 {
			f.push(("q0".into(), x.to_js()));
		}
		if let Some(x) = &self.to {
			f.push(("to".into(), x.to_js()));
		}
		if let Some(x) = &self.vel {
			f.push(("vel".into(), x.to_js()));
		}
		if let Some(x) = &self.verb {
			f.push(("verb".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Pose {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Pose::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"adds" => s.adds = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"asked" => s.asked = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"assist" => s.assist = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"knee" => s.knee = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"late" => s.late = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"lead" => s.lead = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"left" => s.left = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"lift" => s.lift = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"low" => s.low = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"palmed" => s.palmed = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"points" => s.points = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"pos" => s.pos = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"quat" => s.quat = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"slow" => s.slow = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"touchD" => s.touch_d = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"touched" => s.touched = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Pose {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.adds {
			f.push(("adds".into(), x.to_js()));
		}
		if let Some(x) = &self.asked {
			f.push(("asked".into(), x.to_js()));
		}
		if let Some(x) = &self.assist {
			f.push(("assist".into(), x.to_js()));
		}
		if let Some(x) = &self.knee {
			f.push(("knee".into(), x.to_js()));
		}
		if let Some(x) = &self.late {
			f.push(("late".into(), x.to_js()));
		}
		if let Some(x) = &self.lead {
			f.push(("lead".into(), x.to_js()));
		}
		if let Some(x) = &self.left {
			f.push(("left".into(), x.to_js()));
		}
		if let Some(x) = &self.lift {
			f.push(("lift".into(), x.to_js()));
		}
		if let Some(x) = &self.low {
			f.push(("low".into(), x.to_js()));
		}
		if let Some(x) = &self.palmed {
			f.push(("palmed".into(), x.to_js()));
		}
		if let Some(x) = &self.points {
			f.push(("points".into(), x.to_js()));
		}
		if let Some(x) = &self.pos {
			f.push(("pos".into(), x.to_js()));
		}
		if let Some(x) = &self.quat {
			f.push(("quat".into(), x.to_js()));
		}
		if let Some(x) = &self.slow {
			f.push(("slow".into(), x.to_js()));
		}
		if let Some(x) = &self.touch_d {
			f.push(("touchD".into(), x.to_js()));
		}
		if let Some(x) = &self.touched {
			f.push(("touched".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Gait {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Gait::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"feet" => s.feet = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"knelt" => s.knelt = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"lastB" => s.last_b = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"owed" => s.owed = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"p" => s.p = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"seat" => s.seat = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"yaw" => s.yaw = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Gait {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.feet {
			f.push(("feet".into(), x.to_js()));
		}
		if let Some(x) = &self.knelt {
			f.push(("knelt".into(), x.to_js()));
		}
		if let Some(x) = &self.last_b {
			f.push(("lastB".into(), x.to_js()));
		}
		if let Some(x) = &self.owed {
			f.push(("owed".into(), x.to_js()));
		}
		if let Some(x) = &self.p {
			f.push(("p".into(), x.to_js()));
		}
		if let Some(x) = &self.seat {
			f.push(("seat".into(), x.to_js()));
		}
		if let Some(x) = &self.yaw {
			f.push(("yaw".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Wrist {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Wrist::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"best" => s.best = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"first" => s.first = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"n" => s.n = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Wrist {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.best {
			f.push(("best".into(), x.to_js()));
		}
		if let Some(x) = &self.first {
			f.push(("first".into(), x.to_js()));
		}
		if let Some(x) = &self.n {
			f.push(("n".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Line {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Line::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
					"L" => s.l = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"N" => s.n = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"R" => s.r = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"along" => s.along = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"anchors" => s.anchors = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"events" => s.events = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"id" => s.id = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"keys" => s.keys = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"out" => s.out = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"seg" => s.seg = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"shownKeys" => s.shown_keys = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"told" => s.told = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"v" => s.v = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					"x" => s.x = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for Line {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
		if let Some(x) = &self.l {
			f.push(("L".into(), x.to_js()));
		}
		if let Some(x) = &self.n {
			f.push(("N".into(), x.to_js()));
		}
		if let Some(x) = &self.r {
			f.push(("R".into(), x.to_js()));
		}
		if let Some(x) = &self.along {
			f.push(("along".into(), x.to_js()));
		}
		if let Some(x) = &self.anchors {
			f.push(("anchors".into(), x.to_js()));
		}
		if let Some(x) = &self.events {
			f.push(("events".into(), x.to_js()));
		}
		if let Some(x) = &self.id {
			f.push(("id".into(), x.to_js()));
		}
		if let Some(x) = &self.keys {
			f.push(("keys".into(), x.to_js()));
		}
		if let Some(x) = &self.out {
			f.push(("out".into(), x.to_js()));
		}
		if let Some(x) = &self.seg {
			f.push(("seg".into(), x.to_js()));
		}
		if let Some(x) = &self.shown_keys {
			f.push(("shownKeys".into(), x.to_js()));
		}
		if let Some(x) = &self.told {
			f.push(("told".into(), x.to_js()));
		}
		if let Some(x) = &self.v {
			f.push(("v".into(), x.to_js()));
		}
		if let Some(x) = &self.x {
			f.push(("x".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

#[test]
fn null_pose_needs_a_solve() {
	let c = Char::from_js(&JsVal::object(vec![("pose".into(), JsVal::Null), ("solved".into(), JsVal::Null)]));
	assert!(c.pose.is_none() && c.solved.is_none());
}
