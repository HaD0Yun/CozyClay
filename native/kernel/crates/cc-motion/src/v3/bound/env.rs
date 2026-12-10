//! compiler/seam `Env` for `Ports`: the neighbouring motion3 modules the compiler calls (group seam-env). Installed
//! per thread with `seam::install(Rc::new(Ports))`.
//!
//! Each method is the call of the ported function its JS twin imports. The compiler holds scene and spec data as JS
//! values and poses as { pos, R } objects; the ported modules take JSON data and `Pose3`, so each method converts on the
//! way in and out (conv.rs). The caches the JS keeps in WeakMaps on an object live here per object:
//! - on a compile `out` (object-pose.js frameAt's frames and its carried, rider and spring caches, free-motion's): per
//!   compile and bake (`with_compiled`): the Rust `Out` is no shared object, so it is known by its address and its bake.
//! - on a spec or a scene (free-motion's from compile.js objectTracks; the JSON form of the data): per JS value, by the
//!   identity of its shared storage (`data`).
use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::{Rc, Weak};

use cc_doc::json::Value;

use super::conv::{js_of, pose_skeleton, value_of};
use super::hold::HeldKeys;
use super::keys::{map_at, solve_at};
use super::{Compiled, Ports};
use crate::js::JsVal;
use crate::v3::body::{self, Body as SkinBody, WristBody as Skin, HAND_CLEAR};
use crate::v3::carried;
use crate::v3::compiler::channels::Baked;
use crate::v3::compiler::compile::{m3_js, m3_of, v3_js, v3_of, Engine, Out, Solved};
use crate::v3::compiler::hold::Pose3;
use crate::v3::compiler::math::{M3, V3};
use crate::v3::compiler::pose::{Chans, Res};
use crate::v3::compiler::seam::{BodyModel, HoldHook, Now, TimeMap, WristBody};
use crate::v3::compiler::skeleton::{Skeleton, State};
use crate::v3::edit_lanes::Body;
use crate::v3::edit_vals::{entries, get};
use crate::v3::fix::index::{fix_options, FIX_KEYS};
use crate::v3::free_motion::{self, FreeCache, FreeCtx};
use crate::v3::object_pose::{self, PoseCache};
use crate::v3::qa::checks::QA_LIMITS;
use crate::v3::qa::geometry::sd_box;
use crate::v3::qa::goals::{self, GOAL_KINDS, ONE_REF};
use crate::v3::qa::host::ObjBox;
use crate::v3::schema::fields as sf;
use crate::v3::shapes::{self, Entry, Shape};
use crate::v3::sockets::{self, Socket, WorldSocket};

// ---- per-object caches ----

/// The caches the JS keeps on one compile `out`: object-pose's and free-motion's (handed to the `Compiled` a call reads
/// the compile through) and frameAt's frames solved outside the window.
struct OutCaches {
	addr: usize,
	/// The bake they were made on: held weakly, so no later bake takes its address while the entry is kept.
	baked: Weak<Baked>,
	pose: PoseCache,
	free: FreeCache,
	solved: HashMap<u64, Rc<Solved>>,
}

/// How many compiles' caches a thread keeps (the oldest goes first).
const KEPT_OUTS: usize = 8;
/// How many specs' and scenes' JSON forms a thread keeps.
const KEPT_DATA: usize = 16;

thread_local! {
	static OUTS: RefCell<Vec<OutCaches>> = const { RefCell::new(Vec::new()) };
	static DATA: RefCell<Vec<(JsVal, Rc<Value>)>> = const { RefCell::new(Vec::new()) };
	static FREE: RefCell<Vec<(JsVal, JsVal, Rc<FreeCache>)>> = const { RefCell::new(Vec::new()) };
}

/// Runs `run` on the caches of compile `out` (made on its first use, and again after a rebake).
fn out_caches<T>(out: &Out, run: impl FnOnce(&mut OutCaches) -> T) -> T {
	let addr = out as *const Out as usize;
	let baked = Rc::downgrade(&out.baked.borrow());
	OUTS.with(|o| {
		let mut all = o.borrow_mut();
		let i = match all.iter().position(|c| c.addr == addr && c.baked.ptr_eq(&baked)) {
			Some(i) => i,
			None => {
				all.retain(|c| c.addr != addr);
				if all.len() >= KEPT_OUTS {
					all.remove(0);
				}
				all.push(OutCaches { addr, baked, pose: PoseCache::default(), free: FreeCache::default(), solved: HashMap::new() });
				all.len() - 1
			}
		};
		run(&mut all[i])
	})
}

/// object-pose.js's functions on compile `out`: `run` reads it through a `Compiled` that carries the caches the JS keeps
/// on `out`. A call inside `run` on the same compile starts from empty caches (what it finds is found again).
pub fn with_compiled<T>(out: &Out, run: impl FnOnce(&Compiled<&Out>) -> T) -> T {
	let (pose, free) = out_caches(out, |c| (std::mem::take(&mut c.pose), std::mem::take(&mut c.free)));
	let mut c = Compiled::of(out);
	c.pose_cache = pose;
	c.free_cache = free;
	let r = run(&c);
	let Compiled { pose_cache, free_cache, .. } = c;
	out_caches(out, |e| {
		e.pose = pose_cache;
		e.free = free_cache;
	});
	r
}

/// The address of a JS object's or array's shared storage (None for a plain value).
fn storage(v: &JsVal) -> Option<usize> {
	match v {
		JsVal::Obj(s) => Some(std::sync::Arc::as_ptr(&s.0) as *const () as usize),
		JsVal::Arr(s) => Some(std::sync::Arc::as_ptr(&s.0) as *const () as usize),
		_ => None,
	}
}

/// A JS value as JSON data, made once per value: the value is kept with it, so its storage is shared and a write to the
/// value copies it first (the same storage is the same data).
fn data(v: &JsVal) -> Rc<Value> {
	let Some(at) = storage(v) else { return Rc::new(value_of(v)) };
	if let Some(d) = DATA.with(|d| d.borrow().iter().find(|(k, _)| storage(k) == Some(at)).map(|(_, d)| d.clone())) {
		return d;
	}
	let d = Rc::new(value_of(v));
	DATA.with(|all| {
		let mut all = all.borrow_mut();
		if all.len() >= KEPT_DATA {
			all.remove(0);
		}
		all.push((v.clone(), d.clone()));
	});
	d
}

/// free-motion's caches for a { spec, scene } (the JS keys them on those objects).
fn free_cache(spec: &JsVal, scene: &JsVal) -> Rc<FreeCache> {
	let key = (storage(spec), storage(scene));
	let found = FREE.with(|f| f.borrow().iter().find(|(a, b, _)| key.0.is_some() && (storage(a), storage(b)) == key).map(|(_, _, c)| c.clone()));
	if let Some(c) = found {
		return c;
	}
	let c = Rc::new(FreeCache::default());
	if key.0.is_some() {
		FREE.with(|all| {
			let mut all = all.borrow_mut();
			if all.len() >= KEPT_OUTS {
				all.remove(0);
			}
			all.push((spec.clone(), scene.clone(), c.clone()));
		});
	}
	c
}

// ---- shapes ----

/// A JS String(v).
fn js_str(v: &JsVal) -> String {
	match v {
		JsVal::Undef => crate::v3::jsv::js_string(None),
		JsVal::Str(s) => s.clone(),
		_ => crate::v3::jsv::js_string(Some(&value_of(v))),
	}
}

/// A { pos, R } object as a pose (a missing part reads NaN, as undefined does in the arithmetic).
fn pose_of(v: &JsVal) -> Pose3 {
	Pose3 { pos: v3_of(v.get("pos")).unwrap_or([f64::NAN; 3]), r: m3_of(v.get("R")).unwrap_or([[f64::NAN; 3]; 3]) }
}

/// A pose as the { pos, R } object.
pub fn pose_js(p: &Pose3) -> JsVal {
	JsVal::object(vec![("pos".into(), v3_js(p.pos)), ("R".into(), m3_js(&p.r))])
}

fn opt_v3(v: Option<V3>) -> JsVal {
	v.map(v3_js).unwrap_or(JsVal::Undef)
}
fn opt_num(v: Option<f64>) -> JsVal {
	v.map(JsVal::Num).unwrap_or(JsVal::Undef)
}

/// A socket object as sockets.rs holds it.
fn socket_of(v: &JsVal) -> Socket {
	let d = value_of(v);
	let mut s = Socket { name: crate::v3::edit_vals::text(get(&d, "name")), owner: crate::v3::edit_vals::text(get(&d, "owner")), ..Default::default() };
	for (k, x) in entries(&d) {
		let v3 = || crate::v3::edit_vals::v3_of(x);
		match k.as_str() {
			"at" => s.at = v3(),
			"axis" => s.axis = v3(),
			"from" => s.from = v3(),
			"thumb" => s.thumb = v3(),
			"radius" => s.radius = x.as_f64(),
			"rim" => s.rim = x.as_f64(),
			"normal" => s.normal = v3(),
			"name" | "owner" => {}
			_ => s.extra.push((k.clone(), x.clone())),
		}
	}
	s
}

/// A socket as the JS object: its fields, then name and owner.
fn socket_js(s: &Socket) -> JsVal {
	let mut o: Vec<(String, JsVal)> = Vec::new();
	let mut put = |k: &str, v: JsVal| {
		if v != JsVal::Undef {
			o.push((k.to_string(), v));
		}
	};
	put("at", opt_v3(s.at));
	put("axis", opt_v3(s.axis));
	put("from", opt_v3(s.from));
	put("thumb", opt_v3(s.thumb));
	put("radius", opt_num(s.radius));
	put("rim", opt_num(s.rim));
	put("normal", opt_v3(s.normal));
	for (k, x) in &s.extra {
		put(k, js_of(x));
	}
	put("name", JsVal::Str(s.name.clone()));
	put("owner", JsVal::Str(s.owner.clone()));
	JsVal::object(o)
}

/// A world socket object as sockets.rs holds it.
fn world_of(w: &JsVal) -> WorldSocket {
	let num = |k: &str| w.get(k).num();
	WorldSocket {
		p: v3_of(w.get("p")).unwrap_or([f64::NAN; 3]),
		axis: v3_of(w.get("axis")),
		from: v3_of(w.get("from")),
		thumb: v3_of(w.get("thumb")),
		radius: num("radius"),
		// `if (w.rim)`: a rim of 0 is none
		rim: num("rim").filter(|r| *r != 0.0 && !r.is_nan()),
		normal: v3_of(w.get("normal")),
		down: v3_of(w.get("down")),
	}
}

/// socketWorld's object: { p, axis, from, thumb, radius, ...(rim ? { rim, normal } : {}) }.
fn world_js(w: &WorldSocket) -> JsVal {
	let mut o = vec![("p".to_string(), v3_js(w.p)), ("axis".into(), opt_v3(w.axis)), ("from".into(), opt_v3(w.from)), ("thumb".into(), opt_v3(w.thumb)), ("radius".into(), opt_num(w.radius))];
	if let Some(rim) = w.rim {
		o.push(("rim".into(), JsVal::Num(rim)));
		o.push(("normal".into(), opt_v3(w.normal)));
	}
	if let Some(d) = w.down {
		o.push(("down".into(), v3_js(d)));
	}
	JsVal::object(o)
}

fn skin(wb: &WristBody) -> &Skin {
	wb.downcast_ref::<Skin>().expect("seam-env: a wrist body is body.rs WristBody")
}

fn strings(list: &[&str]) -> Vec<String> {
	list.iter().map(|s| s.to_string()).collect()
}

/// schema/fields.js's lists by export name.
fn field_list(name: &str) -> Option<&'static [&'static str]> {
	Some(match name {
		"SPEC_FIELDS" => &sf::SPEC_FIELDS,
		"KEY_FIELDS" => &sf::KEY_FIELDS,
		"USE_FIELDS" => &sf::USE_FIELDS,
		"PROP_FIELDS" => &sf::PROP_FIELDS,
		"FIT_FIELDS" => &sf::FIT_FIELDS,
		"WALK_FIELDS" => &sf::WALK_FIELDS,
		"CHECK_FIELDS" => &sf::CHECK_FIELDS,
		"GOAL_FIELDS" => &sf::GOAL_FIELDS,
		"OBJECT_KEY_FIELDS" => &sf::OBJECT_KEY_FIELDS,
		"FALL_FIELDS" => &sf::FALL_FIELDS,
		"SPRING_FIELDS" => &sf::SPRING_FIELDS,
		"PROBE_FIELDS" => &sf::PROBE_FIELDS,
		"REF_KINDS" => &sf::REF_KINDS,
		_ => return None,
	})
}

/// schema/fields.js's tables by export name.
fn field_table(name: &str) -> &'static [(&'static str, &'static [&'static str])] {
	match name {
		"ANCHOR_FIELDS" => &sf::ANCHOR_FIELDS,
		"OBJECT_FIELDS" => &sf::OBJECT_FIELDS,
		"CHECK_ENTRY_FIELDS" => &sf::CHECK_ENTRY_FIELDS,
		_ => &[],
	}
}

impl crate::v3::compiler::seam::Env for Ports {
	// ---- body.js ----
	fn wrist_body(&self, sk: &Skeleton) -> Option<WristBody> {
		body::wrist_body(sk).map(|w| Rc::new(w) as Rc<dyn Any>)
	}
	fn body_distance(&self, wb: &WristBody, s: &State, p: V3) -> f64 {
		let w = skin(wb);
		body::body_distance(&w.body, s, p, Some(&w.skip)).0
	}
	fn keep_out(&self, wb: &WristBody, sk: &Skeleton, s: &State, p: V3, clear: f64) -> Option<V3> {
		let w = skin(wb);
		body::keep_out(&w.body, sk, s, p, clear, Some(&w.skip))
	}
	fn hand_clear(&self) -> f64 {
		HAND_CLEAR
	}
	/// body.rs computes the centres per call (no cache to forget).
	fn forget_centres(&self, _: &State) {}
	fn body_for(&self, sk: &Skeleton) -> Option<BodyModel> {
		body::body_for(sk).map(|b| b as Rc<dyn Any>)
	}
	fn segment_depth(&self, body: &BodyModel, sk: &Skeleton, s: &State, bone: usize, a: V3, b: V3) -> f64 {
		let body = body.downcast_ref::<SkinBody>().expect("seam-env: a body model is body.rs Body");
		body::segment_depth(body, sk, s, bone, a, b)
	}
	// ---- shapes.js ----
	fn capsule_depth(&self, entry: &JsVal, a: V3, b: V3, r: f64) -> f64 {
		shapes::capsule_depth(self, &Entry::from_value(&value_of(entry)), a, b, r)
	}
	fn shape_kind(&self, obj: &JsVal) -> String {
		match shapes::shape_of(&Entry::from_value(&value_of(obj))) {
			Shape::Sphere { .. } => "sphere",
			Shape::Cylinder { .. } => "cylinder",
			Shape::Box => "box",
		}
		.to_string()
	}
	// ---- object-pose.js ----
	fn parts_of(&self, scene: &JsVal, id: &str) -> Vec<String> {
		object_pose::parts_of(&data(scene), id)
	}
	fn object_pose_at(&self, out: &Out, id: &str, f: f64, now: Option<&Now>) -> Res<JsVal> {
		let p = with_compiled(out, |c| object_pose::object_pose_at(c, id, f, now.map(|n| n.s)))?;
		Ok(p.map(|p| pose_js(&p)).unwrap_or(JsVal::Null))
	}
	fn hand_of(&self, out: &Out, id: &str, f: f64) -> Res<Option<String>> {
		Ok(with_compiled(out, |c| object_pose::hand_of(c, id, f)))
	}
	fn resting_at(&self, out: &Out, id: &str, f: f64) -> Res<JsVal> {
		Ok(with_compiled(out, |c| object_pose::resting_at(c, id, f)).map(|p| pose_js(&p)).unwrap_or(JsVal::Undef))
	}
	fn span_of(&self, out: &Out, o: &JsVal) -> (f64, f64) {
		let o = value_of(o);
		with_compiled(out, |c| object_pose::span_of(c, &o))
	}
	/// frameAt(out, f): out.frames, or solved once on demand outside the window.
	fn frame_at(&self, out: &Out, f: f64) -> Res<Option<Rc<Solved>>> {
		if f >= 0.0 && f.fract() == 0.0 {
			if let Some(fr) = out.frame(f as usize) {
				return Ok(Some(fr));
			}
		}
		let key = (f + 0.0).to_bits();
		if let Some(fr) = out_caches(out, |c| c.solved.get(&key).cloned()) {
			return Ok(Some(fr));
		}
		let fr = Rc::new(solve_at(out, f, true)?);
		out_caches(out, |c| c.solved.insert(key, fr.clone()));
		Ok(Some(fr))
	}
	// ---- seat.js ----
	fn seats_in_hand(&self, spec: &JsVal, o: &JsVal, scene: &JsVal, id: &str) -> bool {
		crate::v3::seat::seats_in_hand(&data(spec), &value_of(o), &data(scene), id)
	}
	// ---- qa/geometry.js ----
	fn sd_box(&self, p: V3, pos: V3, r: &M3, half: V3) -> f64 {
		sd_box(p, &ObjBox { pos, r: *r, half: Some(half), ignore: false })
	}
	// ---- sockets.js ----
	fn socket_palm(&self, side: &str, w: &JsVal, grasp: &str, fwd: V3, yaw: &JsVal) -> M3 {
		// yawDeg = 0 when left out
		let yaw = match yaw {
			JsVal::Undef => 0.0,
			JsVal::Null => 0.0,
			v => v.num().unwrap_or(f64::NAN),
		};
		sockets::socket_palm(side, &world_of(w), grasp, fwd, yaw)
	}
	fn sockets_of(&self, scene: &JsVal, id: &str) -> Vec<JsVal> {
		sockets::sockets_of(self, &data(scene), id).iter().map(socket_js).collect()
	}
	fn socket_named(&self, scene: &JsVal, id: &str, name: &JsVal) -> JsVal {
		// find(s => s.name === name): a name that is no string finds none
		let Some(name) = name.str() else { return JsVal::Undef };
		sockets::socket_named(self, &data(scene), id, name).map(|s| socket_js(&s)).unwrap_or(JsVal::Undef)
	}
	fn socket_world(&self, sock: &JsVal, pose: &JsVal) -> JsVal {
		let p = pose_of(pose);
		world_js(&sockets::socket_world(&socket_of(sock), p.pos, &p.r))
	}
	fn socket_distance(&self, w: &JsVal, near: V3) -> f64 {
		sockets::socket_distance(&world_of(w), near)
	}
	fn face_from(&self, boxes: &[JsVal], p: V3) -> JsVal {
		let boxes: Vec<Body> = boxes.iter().map(|b| Body::from_value(&value_of(b))).collect();
		opt_v3(sockets::face_from(&boxes, p))
	}
	fn rim_point(&self, w: &JsVal, q: V3) -> (V3, V3) {
		sockets::rim_point(&world_of(w), q)
	}
	fn support_face(&self, half: V3, across: V3, out: V3) -> JsVal {
		let (axis, sign, at) = sockets::support_face(half, across, out, sockets::SUPPORT_MARGIN);
		JsVal::object(vec![("axis".into(), JsVal::Num(axis as f64)), ("sign".into(), JsVal::Num(sign)), ("at".into(), v3_js(at))])
	}
	fn support_height(&self, low: f64, press: f64, gap: f64) -> f64 {
		sockets::support_height(low, press, gap)
	}
	fn gap_under(&self, scene: &JsVal, ids: &[String], points: &JsVal, bodies: &JsVal) -> (f64, Option<String>) {
		let own: BTreeSet<String> = ids.iter().cloned().collect();
		let pts: Vec<V3> = points.arr().unwrap_or(&[]).iter().map(|p| v3_of(p).unwrap_or([f64::NAN; 3])).collect();
		let bodies: Vec<(String, Body)> = crate::v3::compiler::compile::entries(bodies).into_iter().map(|(id, b)| (id, Body::from_value(&value_of(&b)))).collect();
		sockets::gap_under(self, &data(scene), &own, &pts, &bodies)
	}
	fn bottom_points(&self, pose: &JsVal, half: V3) -> JsVal {
		let p = pose_of(pose);
		JsVal::array(sockets::bottom_points(p.pos, &p.r, half).into_iter().map(v3_js).collect())
	}
	fn support_consts(&self) -> (f64, f64, f64) {
		(sockets::SUPPORT_CLEAR, sockets::SUPPORT_SLIDE, sockets::SUPPORT_LEAD)
	}
	// ---- scene.js ----
	fn group_of(&self, scene: &JsVal, id: &str) -> JsVal {
		let groups = crate::v3::scene::groups_of(&data(scene));
		match get(&groups, id) {
			Value::Null => JsVal::Undef,
			g => js_of(g),
		}
	}
	// ---- people.js ----
	fn person_joint(&self, scene: &JsVal, person: &JsVal, bone: &JsVal, f: f64) -> Option<V3> {
		crate::v3::people::person_joint(&data(scene), &js_str(person), &js_str(bone), f)
	}
	fn people_list(&self, scene: &JsVal) -> String {
		crate::v3::people::people_list(&data(scene))
	}
	// ---- carried.js ----
	fn is_carried(&self, o: &JsVal) -> bool {
		carried::is_carried(&value_of(o))
	}
	fn is_follow(&self, o: &JsVal) -> bool {
		carried::is_follow(&value_of(o))
	}
	fn is_switch(&self, o: &JsVal) -> bool {
		carried::is_switch(&value_of(o))
	}
	fn moves_record(&self, o: &JsVal) -> bool {
		carried::moves_record(&value_of(o))
	}
	fn hinge_pose(&self, entry: &JsVal, o: &JsVal, baked: &Baked, f: f64) -> JsVal {
		let (p, angle) = carried::hinge_pose(&value_of(entry), &value_of(o), baked, f);
		JsVal::object(vec![("pos".into(), v3_js(p.pos)), ("R".into(), m3_js(&p.r)), ("angle".into(), JsVal::Num(angle))])
	}
	fn compose(&self, a: &JsVal, b: &JsVal) -> JsVal {
		pose_js(&carried::compose(&pose_of(a), &pose_of(b)))
	}
	fn relative(&self, a: &JsVal, b: &JsVal) -> JsVal {
		pose_js(&carried::relative(&pose_of(a), &pose_of(b)))
	}
	// ---- free-motion.js ----
	fn is_free(&self, o: &JsVal) -> bool {
		free_motion::is_free(&value_of(o))
	}
	fn free_swung_at(&self, spec: &JsVal, scene: &JsVal, time_map: Option<&TimeMap>, id: &str, f: f64) -> Res<JsVal> {
		let (spec_v, scene_v, cache) = (data(spec), data(scene), free_cache(spec, scene));
		let map = time_map.map(|m| move |x: f64| map_at(m, x));
		let ctx = FreeCtx {
			l: self,
			spec: &spec_v,
			scene: &scene_v,
			time_map: map.as_ref().map(|m| m as &dyn Fn(f64) -> f64),
			map_id: time_map.map(|m| Rc::as_ptr(m) as *const () as usize).unwrap_or(0),
			cache: &cache,
		};
		Ok(free_motion::free_swung_at(&ctx, id, f).map(|p| pose_js(&p)).unwrap_or(JsVal::Undef))
	}
	// ---- fix/index.js, fix/self.js ----
	fn fix_options(&self, fix: &JsVal) -> JsVal {
		let fix = if *fix == JsVal::Undef { None } else { Some(value_of(fix)) };
		js_of(&fix_options(fix.as_ref()).to_value())
	}
	fn fix_keys(&self) -> Vec<String> {
		strings(&FIX_KEYS)
	}
	fn apply_fixes(&self, out: &Out, fix: &JsVal, engine: &dyn Engine, whole: bool, repair: bool) -> Res<JsVal> {
		super::fix_host::apply_fixes(out, fix, engine, whole, repair)
	}
	fn fit_weight(&self, spec: &JsVal, c: &Chans, k: &str) -> f64 {
		crate::v3::fix::self_::fit_weight(&data(spec), &value_of(&c.to_js()), k)
	}
	// ---- object-keys.js ----
	fn hold_hook(&self, out: &Out) -> Option<Rc<dyn HoldHook>> {
		HeldKeys::of(out).map(|h| Rc::new(h) as Rc<dyn HoldHook>)
	}
	// ---- load.js ----
	fn sag_of(&self, out: &Out, k: &str, f: f64, s: &State, target: V3, w: f64) -> Res<Option<V3>> {
		let (spec, scene) = (data(&out.ctx.spec), data(&out.ctx.scene));
		Ok(with_compiled(out, |c| crate::v3::load::sag_of(&spec, &scene, &out.ctx.sk, &|o| object_pose::span_of(c, o), k, f, s, target, w)))
	}
	// ---- schema/fields.js ----
	fn fields(&self, name: &str) -> Vec<String> {
		field_list(name).map(strings).unwrap_or_default()
	}
	fn fields_of(&self, table: &str, key: &str) -> Option<Vec<String>> {
		field_table(table).iter().find(|(k, _)| *k == key).map(|(_, f)| strings(f))
	}
	fn table_keys(&self, table: &str) -> Vec<String> {
		field_table(table).iter().map(|(k, _)| k.to_string()).collect()
	}
	// ---- refs.js ----
	fn check_ref(&self, spec: &JsVal, err: &mut dyn FnMut(String), sk: Option<&Skeleton>, scene: &JsVal, at: &str, reference: &str) -> bool {
		let sk = sk.map(pose_skeleton);
		crate::v3::refs::check_ref(self, &data(spec), err, sk.as_ref(), &data(scene), at, reference, &strings(&sf::REF_KINDS))
	}
	// ---- qa/goals.js ----
	fn goal_kind_names(&self) -> Vec<String> {
		strings(&GOAL_KINDS)
	}
	fn one_ref(&self, kind: &str) -> bool {
		ONE_REF.contains(&kind)
	}
	fn goal_kinds(&self, g: &JsVal) -> Vec<String> {
		strings(&goals::goal_kinds(&value_of(g)))
	}
	fn goal_name(&self, g: &JsVal, i: usize) -> String {
		goals::goal_name(&value_of(g), i)
	}
	// ---- qa/checks.js ----
	fn qa_limit_names(&self) -> Vec<String> {
		QA_LIMITS.iter().map(|(k, _)| k.to_string()).collect()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::compiler::seam::Env;
	use crate::v3::compiler::skeleton::{create_skeleton_text, rest_state, shipped_rig};

	fn js(text: &str) -> JsVal {
		crate::js::parse(text).unwrap()
	}

	#[test]
	fn ports_answer_as_the_modules() {
		let p = Ports;
		// carried.js
		assert!(p.is_carried(&js(r#"{"prop":"hand"}"#)) && !p.is_follow(&js(r#"{"prop":"hand"}"#)));
		assert!(p.is_switch(&js(r#"{"visible":"lamp"}"#)) && !p.moves_record(&js(r#"{"visible":"lamp"}"#)));
		// a turned pose composed with its inverse's relative is itself
		let a = js(r#"{"pos":[1,2,3],"R":[[0,-1,0],[1,0,0],[0,0,1]]}"#);
		let b = js(r#"{"pos":[0,1,0],"R":[[1,0,0],[0,1,0],[0,0,1]]}"#);
		let back = p.compose(&a, &p.relative(&a, &b));
		assert_eq!(v3_of(back.get("pos")), Some([0.0, 1.0, 0.0]));
		// fix/index.js fixOptions: everything on, penetration 0, in FIX_KEYS order
		let fix = p.fix_options(&JsVal::Undef);
		let keys: Vec<String> = crate::v3::compiler::compile::entries(&fix).into_iter().map(|(k, _)| k).collect();
		assert_eq!(keys, p.fix_keys());
		assert_eq!(fix.get("self"), &JsVal::Bool(true));
		assert_eq!(fix.get("penetration"), &JsVal::Num(0.0));
		assert_eq!(p.fix_options(&JsVal::Bool(false)).get("reach"), &JsVal::Bool(false));
		// schema/fields.js
		assert_eq!(p.fields("KEY_FIELDS"), vec!["f", "set", "step", "src"]);
		assert_eq!(p.fields_of("ANCHOR_FIELDS", "bone"), Some(vec!["bone".to_string(), "offset".to_string()]));
		assert_eq!(p.table_keys("OBJECT_FIELDS"), vec!["hinge", "carry", "switch", "follow", "free"]);
		// qa/goals.js, qa/checks.js
		assert_eq!(p.goal_kinds(&js(r#"{"near":["a","b"],"tol":0.1}"#)), vec!["near"]);
		assert_eq!(p.goal_name(&js(r#"{"near":[]}"#), 2), "goals[2]");
		assert!(p.one_ref("still") && !p.one_ref("near"));
		assert_eq!(p.qa_limit_names()[0], "allow");
		// body.js on the X Bot
		let sk = create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap();
		let wb = p.wrist_body(&sk).expect("the X Bot has a fitted body");
		let s = rest_state(&sk);
		let spine = s.p[sk.i("Spine1")];
		let w = wb.downcast_ref::<Skin>().unwrap();
		assert_eq!(p.body_distance(&wb, &s, spine), body::body_distance(&w.body, &s, spine, Some(&w.skip)).0);
		assert!(p.body_distance(&wb, &s, spine) < p.body_distance(&wb, &s, [spine[0], spine[1], spine[2] + 2.0]));
		assert_eq!(p.keep_out(&wb, &sk, &s, [spine[0], spine[1], spine[2] + 2.0], p.hand_clear()), None);
	}

	/// sockets.js on a thin bar (sockets.rs reads a record's parts through edit_lanes Lanes for Ports).
	#[test]
	#[ignore = "runs once group seam-lanes is joined (Lanes for Ports)"]
	fn sockets_of_a_bar() {
		let p = Ports;
		// sockets.js: a thin bar is a socket of its own, through its centre along its long axis
		let scene = js(r#"{"objects":{"bar":{"pos":[0,1,0],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.3,0.02,0.02],"renderer":"box"}}}"#);
		let socks = p.sockets_of(&scene, "bar");
		assert_eq!(socks.len(), 1);
		assert_eq!(socks[0].get("name").str(), Some("bar"));
		let w = p.socket_world(&socks[0], &scene.get("objects").get("bar").clone());
		assert_eq!(v3_of(w.get("p")), Some([0.0, 1.02, 0.0]));
		assert_eq!(v3_of(w.get("axis")), Some([1.0, 0.0, 0.0]));
		assert!((p.socket_distance(&w, [0.2, 1.12, 0.0]) - 0.1).abs() < 1e-12);
		assert_eq!(p.socket_named(&scene, "bar", &JsVal::Str("none".into())), JsVal::Undef);
		assert_eq!(p.shape_kind(scene.get("objects").get("bar")), "box");
		assert_eq!(p.parts_of(&scene, "bar"), vec!["bar"]);
		assert_eq!(p.group_of(&scene, "bar"), JsVal::Undef);
		// the bar stands on the ground: its bottom points are 1 m over it
		let (gap, on) = p.gap_under(&scene, &[], &p.bottom_points(scene.get("objects").get("bar"), [0.3, 0.02, 0.02]), &JsVal::object(vec![]));
		assert!((gap - 1.0).abs() < 1e-12 && on.is_none());
	}

	#[test]
	fn hinge_turns_the_record() {
		let mut baked = Baked::default();
		baked.set_nums("door", vec![0.0, 90.0]);
		let entry = js(r#"{"pivot":[1,0,0],"axis":[0,1,0],"channel":"door"}"#);
		let rest = js(r#"{"pos":[2,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]]}"#);
		let at0 = Ports.hinge_pose(&entry, &rest, &baked, 0.0);
		assert_eq!(v3_of(at0.get("pos")), Some([2.0, 0.0, 0.0]));
		let at1 = Ports.hinge_pose(&entry, &rest, &baked, 1.0);
		let p = v3_of(at1.get("pos")).unwrap();
		// 90 degrees about +Y from the pivot: +X goes to -Z
		assert!((p[0] - 1.0).abs() < 1e-12 && p[1].abs() < 1e-12 && (p[2] + 1.0).abs() < 1e-12);
		assert_eq!(at1.get("angle"), &JsVal::Num(90.0));
		// a frame the channel has no value for: angle 0
		assert_eq!(Ports.hinge_pose(&entry, &rest, &baked, 5.0).get("angle"), &JsVal::Num(0.0));
	}
}
