//! src/motion3/free-motion.js. C17. Objects nobody holds (a can inside a machine, a box on a shelf) move by keys and
//! fall. spec.objects[id] with no prop, follow or hinge field, for a body or a group (its root):
//!   keys  [{ f, pos, rot | aim (+ roll) }]   the world pose of its root at frame f, on the curve held keys use
//!         (object_keys.rs keyed_pose). Before the first key of a run it stays where it was (its scene pose, or where it
//!         landed), after the last it holds the last key.
//!   fall  { at, onto?, bounce?, tumble?, v? } or a list   from where it is at frame `at` it falls under gravity (G m/s^2)
//!         onto the top of the highest still body under the centre of its parts (onto: that object's top; nothing
//!         below: the floor, y 0) and comes to rest on a stable face (settle.rs). tumble: false drops it straight down as
//!         it was, bouncing at most once (bounce: the restitution 0..0.6, default 0.25, never higher than BOUNCE_MAX m).
//! Keys and falls chain in frame order: a fall starts from the pose the keys before it leave, keys after a fall take
//! over at their first frame. A carry takes fall too: before its grab or from its release on. Pure over the spec, the
//! scene and the time map.
//!
//! The JS caches its timelines and shapes per scene and its spring walks per spec (WeakMaps); here the caller holds one
//! `FreeCache` per spec and scene and passes it in `FreeCtx`. settle.rs reaches gravity and flight time through
//! `Lanes`, so the context carries one.
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use super::carried::{compose, is_carried, moves_record, relative};
use super::compiler::hold::Pose3;
use super::compiler::math::{add, apply, i3, quat_from_mat, sub, t, V3};
use super::compiler::spring::{spring_length, spring_opts, spring_rest, spring_step, swing_of, swung_pose, SpringState};
use super::edit_lanes::{Body, Lanes, Pose as EPose};
use super::edit_vals::{arr, entries, get, has, plain};
use super::flight::{drift, fall_velocity, flight_time, landing_with, moves, Landing, Pose as FPose};
use super::object_keys::{curve_of, keyed_pose, pose_of, Curve};
use super::scene::groups_of;
use super::settle::{air_path, settle_path, settled_at, shape_of, spin_energy, spin_of, AirPath, SettlePath, Shape, TIP};
use crate::math as jm;
use cc_doc::json::Value;

/// Gravity, m/s^2.
pub const G: f64 = 9.8;
/// The highest a bounce goes, metres.
pub const BOUNCE_MAX: f64 = 0.03;
const BOUNCE: f64 = 0.25;
/// A support's top may sit this far above the lowest point of what rests on it (m).
pub const TOUCH: f64 = 0.005;
const HELD_OR_HINGED: [&str; 5] = ["prop", "follow", "pivot", "axis", "channel"];

/// isFree(o): a free entry (C17): no prop, follow or hinge field, and keys or fall.
pub fn is_free(o: &Value) -> bool {
	plain(o) && HELD_OR_HINGED.iter().all(|k| !has(o, k)) && (has(o, "keys") || has(o, "fall"))
}

/// fallsOf(o): the falls of an entry (fall is one or a list), as given.
fn falls_of(o: &Value) -> Vec<Value> {
	match o.get("fall") {
		None => Vec::new(),
		Some(Value::Arr(a)) => a.clone(),
		Some(f) => vec![f.clone()],
	}
}

/// restOf(scene, id): the scene pose of a body or a group root, or None.
pub fn rest_of(scene: &Value, id: &str) -> Option<Pose3> {
	let e = get(get(scene, "objects"), id);
	if !e.is_null() {
		return Some(pose_of(e));
	}
	let groups = groups_of(scene);
	let g = get(&groups, id);
	(!g.is_null()).then(|| pose_of(g))
}

/// partsIn(scene, id): the bodies that are id or under it.
pub fn parts_in(scene: &Value, id: &str) -> Vec<String> {
	entries(get(scene, "objects")).iter().filter(|(k, o)| k == id || arr(get(o, "ancestors")).iter().any(|a| a.as_str() == Some(id))).map(|(k, _)| k.clone()).collect()
}

/// A base-pivot box { pos, R, half }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxPose {
	pub pos: V3,
	pub r: [[f64; 3]; 3],
	pub half: V3,
}

impl BoxPose {
	pub fn of(v: &Value) -> BoxPose {
		let b = Body::from_value(v);
		BoxPose { pos: b.pos, r: b.r, half: b.half }
	}
}

/// corners(box): the 8 corners of a base-pivot box.
pub fn corners(b: &BoxPose) -> Vec<V3> {
	let mut out = Vec::with_capacity(8);
	for x in [-1.0, 1.0] {
		for y in [0.0, 2.0] {
			for z in [-1.0, 1.0] {
				out.push(add(b.pos, apply(&b.r, [x * b.half[0], y * b.half[1], z * b.half[2]])));
			}
		}
	}
	out
}
/// topOf(box)
pub fn top_of(b: &BoxPose) -> f64 {
	jm::max_of(&corners(b).iter().map(|p| p[1]).collect::<Vec<_>>())
}
/// under(box, p): the vertical through x/z point p crosses the footprint of box.
pub fn under(b: &BoxPose, p: V3) -> bool {
	let q = apply(&t(&b.r), sub([p[0], b.pos[1] + b.half[1], p[2]], b.pos));
	q[0].abs() <= b.half[0] && q[2].abs() <= b.half[2]
}

/// moversIn(spec, scene): bodies a spec.objects entry moves (itself or a group above it): they hold nothing up.
fn movers_in(spec: &Value, scene: &Value) -> BTreeSet<String> {
	let objects = get(spec, "objects");
	entries(get(scene, "objects"))
		.iter()
		.filter(|(id, o)| std::iter::once(id.as_str()).chain(arr(get(o, "ancestors")).iter().filter_map(Value::as_str)).any(|k| moves_record(get(objects, k))))
		.map(|(id, _)| id.clone())
		.collect()
}

/// boxesAtRoot(scene, id, root): the part boxes of `id` with its root at world pose `root`.
fn boxes_at_root(scene: &Value, id: &str, root: &Pose3) -> Vec<(String, BoxPose)> {
	let Some(rest) = rest_of(scene, id) else { return Vec::new() };
	parts_in(scene, id)
		.into_iter()
		.map(|p| {
			let e = get(get(scene, "objects"), &p);
			let at = compose(root, &relative(&rest, &pose_of(e)));
			let half = BoxPose::of(e).half;
			(p, BoxPose { pos: at.pos, r: at.r, half })
		})
		.collect()
}

/// landingOf(spec, scene, id, start, onto): what `id` lands on from pose `start`: { support (a body id, or None for the
/// floor), top, h (the drop, m) }.
pub fn landing_of(spec: &Value, scene: &Value, id: &str, start: &Pose3, onto: Option<&str>) -> Landing {
	let boxes = boxes_at_root(scene, id, start);
	if boxes.is_empty() {
		return Landing { support: None, top: 0.0, h: 0.0 };
	}
	let own: BTreeSet<&str> = boxes.iter().map(|b| b.0.as_str()).collect();
	let movers = movers_in(spec, scene);
	let all: Vec<V3> = boxes.iter().flat_map(|b| corners(&b.1)).collect();
	let low = jm::min_of(&all.iter().map(|p| p[1]).collect::<Vec<_>>());
	let sum = all.iter().fold([0.0, 0.0, 0.0], |s, p| add(s, *p));
	let c = sum.map(|v| v / (boxes.len() as f64 * 8.0));
	let keys: Vec<String> = match onto {
		Some(o) => parts_in(scene, o),
		None => entries(get(scene, "objects")).iter().map(|(k, _)| k.clone()).collect(),
	};
	let pool: Vec<String> = keys.into_iter().filter(|k| !own.contains(k.as_str()) && !movers.contains(k)).collect();
	let mut best: Option<(String, f64)> = None;
	for k in &pool {
		let b = BoxPose::of(get(get(scene, "objects"), k));
		let top = top_of(&b);
		if under(&b, c) && top <= low + TOUCH && best.as_ref().map_or(true, |x| top > x.1) {
			best = Some((k.clone(), top));
		}
	}
	// onto an object that is not right below: its highest top, the agent placed it
	if best.is_none() && onto.is_some() {
		for k in &pool {
			let top = top_of(&BoxPose::of(get(get(scene, "objects"), k)));
			if top <= low + TOUCH && best.as_ref().map_or(true, |x| top > x.1) {
				best = Some((k.clone(), top));
			}
		}
	}
	let (support, top) = match best {
		Some((k, t)) => (Some(k), t),
		None => (None, 0.0),
	};
	Landing { support, top, h: jm::max(0.0, low - top) }
}

/// The caches free-motion keeps (timelines and shapes per scene, spring walks per spec): one per spec and scene.
#[derive(Default)]
pub struct FreeCache {
	timelines: RefCell<HashMap<String, (usize, Rc<Vec<Event>>)>>,
	shapes: RefCell<HashMap<String, Option<Shape>>>,
	swings: RefCell<HashMap<String, Swing>>,
}

struct Swing {
	map: usize,
	o: Value,
	states: Vec<SpringState>,
	length: f64,
}

/// What free-motion reads (the JS's ctx { spec, scene, timeMap }): `map_id` names the time map (0: none) for the caches.
pub struct FreeCtx<'a, L: Lanes> {
	pub l: &'a L,
	pub spec: &'a Value,
	pub scene: &'a Value,
	pub time_map: Option<&'a dyn Fn(f64) -> f64>,
	pub map_id: usize,
	pub cache: &'a FreeCache,
}

fn fpose(p: &Pose3) -> FPose {
	FPose { pos: p.pos, r: p.r }
}
fn epose(p: &Pose3) -> EPose {
	EPose { pos: p.pos, r: p.r }
}
fn p3(p: &EPose) -> Pose3 {
	Pose3 { pos: p.pos, r: p.r }
}

/// shapeIn(scene, id): the shape of `id` in its root frame (settle.rs), once per scene.
fn shape_in<L: Lanes>(ctx: &FreeCtx<L>, id: &str) -> Option<Shape> {
	if let Some(s) = ctx.cache.shapes.borrow().get(id) {
		return *s;
	}
	let boxes: Vec<Body> = boxes_at_root(ctx.scene, id, &Pose3 { pos: [0.0; 3], r: i3() }).iter().map(|(_, b)| Body::new(b.pos, b.r, b.half)).collect();
	let s = shape_of(&boxes);
	ctx.cache.shapes.borrow_mut().insert(id.to_string(), s);
	s
}

enum Motion {
	Tumble { air: AirPath, path: SettlePath, start: Pose3 },
	Drop { start: Pose3, v0: V3, thrown: bool, h: f64, tl: f64, tb: f64, vb: f64 },
}

/// A fall's plan: its timing, its pose at a frame, where it rests.
pub struct FallPlan {
	pub t0: f64,
	pub land: f64,
	pub end: f64,
	pub h: f64,
	pub support: Option<String>,
	pub top: f64,
	pub rest: Pose3,
	fps: f64,
	motion: Motion,
}

impl FallPlan {
	/// at(f): the pose at (mapped) frame f.
	pub fn at(&self, f: f64) -> Pose3 {
		let tt = (f - self.t0) / self.fps;
		match &self.motion {
			Motion::Tumble { air, path, start } => {
				if tt <= 0.0 {
					*start
				} else if tt <= air.tl {
					p3(&air.at(tt))
				} else {
					p3(&settled_at(path, tt - air.tl))
				}
			}
			Motion::Drop { start, v0, thrown, h, tl, tb, vb } => {
				if tt <= 0.0 {
					return *start;
				}
				let dy = if tt <= *tl {
					(if *thrown { v0[1] * tt } else { 0.0 }) - 0.5 * G * tt * tt
				} else if tt <= tl + tb {
					-h + vb * (tt - tl) - 0.5 * G * jm::pow(tt - tl, 2.0)
				} else {
					-h
				};
				let d = drift(*v0, tt, *tl);
				Pose3 { pos: [start.pos[0] + d[0], start.pos[1] + if *thrown { dy } else { jm::min(0.0, dy) }, start.pos[2] + d[2]], r: start.r }
			}
		}
	}
}

/// fallPlan(spec, scene, id, start, t0, fall, fps, before): a fall from root pose `start` at (mapped) frame t0. `before`
/// is its pose a frame earlier (a release from the hand), for the spin it is let go with.
#[allow(clippy::too_many_arguments)]
fn fall_plan<L: Lanes>(ctx: &FreeCtx<L>, id: &str, start: &Pose3, t0: f64, fall: &Value, fps: f64, before: Option<&Pose3>) -> FallPlan {
	let (spec, scene) = (ctx.spec, ctx.scene);
	// a throw (fall.v, flight.rs) lands where it comes down
	let v0 = fall_velocity(Some(fall), &fpose(start), before.map(fpose).as_ref(), fps);
	let thrown = moves(v0);
	let onto = get(fall, "onto").as_str();
	let land_at = |pose: &FPose| landing_of(spec, scene, id, &Pose3 { pos: pose.pos, r: pose.r }, onto);
	let land = if thrown {
		let tops: Vec<f64> = entries(get(scene, "objects")).iter().map(|(_, o)| top_of(&BoxPose::of(o))).collect();
		landing_with(&land_at, &fpose(start), v0, G, &tops)
	} else {
		land_at(&fpose(start))
	};
	let shape = if get(fall, "tumble") == &Value::Bool(false) { None } else { shape_in(ctx, id) };
	if let Some(shape) = shape {
		let spin = before.map(|b| spin_of(&b.r, &start.r, fps)).unwrap_or([0.0; 3]);
		let air = air_path(ctx.l, &shape, &epose(start), spin, land.top, fps, v0);
		// a spin tips it the way its top moves (spin x up); a spin about the vertical tips nothing
		let path = settle_path(ctx.l, &shape, &air.at(air.tl), land.top, TIP * land.h + spin_energy(ctx.l, &shape, spin), [-spin[2], 0.0, spin[0]]);
		if !path.steps.is_empty() || spin.iter().any(|v| *v != 0.0 && !v.is_nan()) || thrown {
			return FallPlan {
				t0,
				land: t0 + air.tl * fps,
				end: t0 + (air.tl + path.time) * fps,
				h: land.h,
				support: land.support.clone(),
				top: land.top,
				rest: p3(&path.rest),
				fps,
				motion: Motion::Tumble { air, path, start: *start },
			};
		}
	}
	let h = land.h;
	let tl = if thrown { flight_time(h, v0[1], G) } else { jm::sqrt((2.0 * h) / G) };
	let off = drift(v0, f64::INFINITY, tl);
	let e = jm::min(0.6, jm::max(0.0, get(fall, "bounce").as_f64().unwrap_or(BOUNCE)));
	let vb = jm::min(e * G * tl, jm::sqrt(2.0 * G * BOUNCE_MAX));
	let tb = (2.0 * vb) / G;
	let rest = Pose3 { pos: [start.pos[0] + off[0], start.pos[1] - h, start.pos[2] + off[2]], r: start.r };
	FallPlan { t0, land: t0 + tl * fps, end: t0 + (tl + tb) * fps, h, support: land.support, top: land.top, rest, fps, motion: Motion::Drop { start: *start, v0, thrown, h, tl, tb, vb } }
}

/// One event of an entry: a run of keys (its curve) or a fall (its mapped frame t and, once planned, its plan).
pub enum Event {
	Run { curve: Curve },
	Fall { fall: Value, t: f64, plan: RefCell<Option<Rc<FallPlan>>> },
}

/// eventsOf(o, map, from, to): the events of an entry's falls and key runs in frame order (keys split into runs by the
/// falls between them). The runs are given as their keys; timeline_of makes their curves.
fn events_of(o: &Value, map: &dyn Fn(f64) -> f64, from: f64, to: f64) -> Vec<Result<Vec<Value>, (Value, f64)>> {
	// a carry's keys pose it in hand (C14); only its falls are free
	let mut keys: Vec<Value> = if is_carried(o) { Vec::new() } else { arr(get(o, "keys")).to_vec() };
	keys.sort_by(|a, b| crate::v3::jsv::order(get(a, "f").as_f64().unwrap_or(f64::NAN) - get(b, "f").as_f64().unwrap_or(f64::NAN)));
	let mut falls: Vec<(Value, f64)> = falls_of(o).into_iter().map(|fl| { let tt = map(get(&fl, "at").as_f64().unwrap_or(f64::NAN)); (fl, tt) }).filter(|(_, tt)| *tt >= from && *tt < to).collect();
	falls.sort_by(|a, b| crate::v3::jsv::order(a.1 - b.1));
	let mut events = Vec::new();
	let mut run: Vec<Value> = Vec::new();
	let mut i = 0;
	for k in keys {
		let kf = map(get(&k, "f").as_f64().unwrap_or(f64::NAN));
		while i < falls.len() && falls[i].1 < kf {
			if !run.is_empty() {
				events.push(Ok(std::mem::take(&mut run)));
			}
			events.push(Err(falls[i].clone()));
			i += 1;
		}
		run.push(k);
	}
	if !run.is_empty() {
		events.push(Ok(run));
	}
	while i < falls.len() {
		events.push(Err(falls[i].clone()));
		i += 1;
	}
	events
}

/// walkLanded(events, f, start, plan, keep): the pose events give at mapped frame f, starting from pose `start`, and
/// whether f is on or past a fall's landing with no key lifting it since. `keep` caches each fall's plan on its event.
fn walk_landed(events: &[Event], f: f64, start: Pose3, plan: &dyn Fn(&Pose3, &Value, f64) -> FallPlan, keep: bool) -> (Pose3, bool) {
	let (mut pose, mut landed) = (start, false);
	for e in events {
		match e {
			Event::Run { curve } => {
				let tt = &curve.t;
				if f < tt[0] {
					return (pose, landed);
				}
				if f <= tt[tt.len() - 1] {
					return (keyed_pose(curve, f), false);
				}
				pose = keyed_pose(curve, tt[tt.len() - 1]);
				landed = false;
			}
			Event::Fall { fall, t: ft, plan: cached } => {
				if f < *ft {
					return (pose, landed);
				}
				let p = if keep {
					let had = cached.borrow().clone();
					match had {
						Some(p) => p,
						None => {
							let p = Rc::new(plan(&pose, fall, *ft));
							*cached.borrow_mut() = Some(p.clone());
							p
						}
					}
				} else {
					Rc::new(plan(&pose, fall, *ft))
				};
				if f < p.end {
					return (p.at(f), f >= p.land);
				}
				pose = p.rest;
				landed = true;
			}
		}
	}
	(pose, landed)
}

fn mapper<'a, L: Lanes>(ctx: &'a FreeCtx<L>) -> impl Fn(f64) -> f64 + 'a {
	move |f| match ctx.time_map {
		Some(m) => m(f),
		None => f,
	}
}

/// timelineOf(ctx, id, o, map, part): the events of entry o under the time map, cached per entry and span (key curves
/// built once). part: "before" (up to grab), "after" (from release) or "all".
fn timeline_of<L: Lanes>(ctx: &FreeCtx<L>, id: &str, o: &Value, part: &str, grab: Option<f64>, release: Option<f64>) -> Rc<Vec<Event>> {
	let n = |v: Option<f64>| v.map(jm::num_str).unwrap_or_else(|| "undefined".into());
	let key = format!("{id}|{part}|{}|{}", n(grab), n(release));
	if let Some((m, ev)) = ctx.cache.timelines.borrow().get(&key) {
		if *m == ctx.map_id {
			return ev.clone();
		}
	}
	let rest = rest_of(ctx.scene, id);
	let (from, to) = match part {
		"before" => (f64::NEG_INFINITY, grab.unwrap_or(f64::NAN)),
		"after" => (release.unwrap_or(f64::NAN), f64::INFINITY),
		_ => (f64::NEG_INFINITY, f64::INFINITY),
	};
	let m = mapper(ctx);
	let rq = rest.map(|r| quat_from_mat(&r.r)).unwrap_or([f64::NAN; 4]);
	let events: Vec<Event> = events_of(o, &m, from, to)
		.into_iter()
		.map(|e| match e {
			Ok(run) => Event::Run { curve: curve_of(&Value::obj(vec![("keys", Value::Arr(run))]), &m, &|_| rq, None, 0.0) },
			Err((fall, tt)) => Event::Fall { fall, t: tt, plan: RefCell::new(None) },
		})
		.collect();
	let events = Rc::new(events);
	ctx.cache.timelines.borrow_mut().insert(key, (ctx.map_id, events.clone()));
	events
}

fn fps_of(spec: &Value) -> f64 {
	match get(spec, "fps") {
		Value::Null => 30.0,
		v => v.as_f64().unwrap_or(f64::NAN),
	}
}

/// planner(ctx, id): (start, fall, t) -> fallPlan at the fall's mapped frame.
fn planner<'a, L: Lanes>(ctx: &'a FreeCtx<L>, id: &'a str) -> impl Fn(&Pose3, &Value, f64) -> FallPlan + 'a {
	move |start, fall, tt| fall_plan(ctx, id, start, tt, fall, fps_of(ctx.spec), None)
}

/// freePoseAt(ctx, id, f): the world pose of the root of free entry `id` at absolute frame f: keys and falls from its
/// scene pose. None for an id the scene does not know.
pub fn free_pose_at<L: Lanes>(ctx: &FreeCtx<L>, id: &str, f: f64) -> Option<Pose3> {
	let rest = rest_of(ctx.scene, id)?;
	let o = get(get(ctx.spec, "objects"), id);
	if o.is_null() {
		return None;
	}
	Some(walk_landed(&timeline_of(ctx, id, o, "all", None, None), f, rest, &planner(ctx, id), true).0)
}

/// freeSwungAt(ctx, id, f): freePoseAt turned by the entry's spring (compiler/spring.rs), else freePoseAt: the pendulum
/// walks frames 0..f of the unswung pose and stops dead on a fall's landing.
pub fn free_swung_at<L: Lanes>(ctx: &FreeCtx<L>, id: &str, f: f64) -> Option<Pose3> {
	let pose = free_pose_at(ctx, id, f)?;
	let o = get(get(ctx.spec, "objects"), id);
	let spring = get(o, "spring");
	if !super::edit_vals::truthy(spring) {
		return Some(pose);
	}
	{
		let mut swings = ctx.cache.swings.borrow_mut();
		let fresh = swings.get(id).map_or(true, |c| c.map != ctx.map_id || &c.o != o);
		if fresh {
			let corners: Vec<V3> = parts_in(ctx.scene, id).iter().flat_map(|p| corners(&BoxPose::of(get(get(ctx.scene, "objects"), p)))).collect();
			swings.insert(id.to_string(), Swing { map: ctx.map_id, o: o.clone(), states: Vec::new(), length: spring_length(&corners) });
		}
	}
	let length = ctx.cache.swings.borrow()[id].length;
	let opts = spring_opts(get(spring, "length").as_f64(), get(spring, "stiffness").as_f64(), get(spring, "damping").as_f64(), fps_of(ctx.spec), length);
	let mut k = ctx.cache.swings.borrow()[id].states.len();
	while (k as f64) <= f {
		let prev = if k > 0 { ctx.cache.swings.borrow()[id].states[k - 1].clone() } else { spring_rest() };
		let at = if k as f64 == f { pose } else { free_pose_at(ctx, id, k as f64).unwrap_or(pose) };
		let s = spring_step(&prev, at.pos, &opts);
		// landed, it rests on its face and hangs from nothing: no swing, and none carried on
		let s = if landed_at(ctx, id, k as f64) { SpringState { th: [0.0, 0.0], w: [0.0, 0.0], ..s } } else { s };
		ctx.cache.swings.borrow_mut().get_mut(id).unwrap().states.push(s);
		k += 1;
	}
	let state = ctx.cache.swings.borrow()[id].states.get(f as usize).cloned().unwrap_or_else(spring_rest);
	Some(swung_pose(&pose, swing_of(&state)))
}

/// landedAt(ctx, id, f): free entry `id` at absolute f is on or past a fall's landing and no key has lifted it since.
fn landed_at<L: Lanes>(ctx: &FreeCtx<L>, id: &str, f: f64) -> bool {
	let Some(rest) = rest_of(ctx.scene, id) else { return false };
	let o = get(get(ctx.spec, "objects"), id);
	walk_landed(&timeline_of(ctx, id, o, "all", None, None), f, rest, &planner(ctx, id), true).1
}

/// beforeGrab(ctx, id, o, f, grab): where carry `id` (entry o) is before its grab at absolute f: its scene pose, or where
/// a fall before grab left it.
pub fn before_grab<L: Lanes>(ctx: &FreeCtx<L>, id: &str, o: &Value, f: f64, grab: f64) -> Option<Pose3> {
	let rest = rest_of(ctx.scene, id)?;
	if falls_of(o).is_empty() {
		return Some(rest);
	}
	Some(walk_landed(&timeline_of(ctx, id, o, "before", Some(grab), None), f, rest, &planner(ctx, id), true).0)
}

/// afterRelease(ctx, id, o, f, release, releasePose, beforePose): where carry `id` is at absolute f after its release,
/// from its release pose; None without a fall from the release on.
pub fn after_release<L: Lanes>(ctx: &FreeCtx<L>, id: &str, o: &Value, f: f64, release: f64, release_pose: &Pose3, before_pose: Option<&Pose3>) -> Option<Pose3> {
	release_fall(ctx, id, o, f, release, release_pose, before_pose).map(|r| r.0)
}

/// releaseFall(...): afterRelease and whether f is on or past a landing of those falls: (pose, landed), or None.
pub fn release_fall<L: Lanes>(ctx: &FreeCtx<L>, id: &str, o: &Value, f: f64, release: f64, release_pose: &Pose3, before_pose: Option<&Pose3>) -> Option<(Pose3, bool)> {
	if falls_of(o).is_empty() {
		return None;
	}
	let events = timeline_of(ctx, id, o, "after", None, Some(release));
	if events.is_empty() {
		return None;
	}
	// the release pose comes from the solved body, which a rebake changes: plan these falls afresh
	let plan = |start: &Pose3, fall: &Value, tt: f64| fall_plan(ctx, id, start, tt, fall, fps_of(ctx.spec), if tt <= release + 1.0 { before_pose } else { None });
	Some(walk_landed(&events, f, *release_pose, &plan, false))
}

/// fallsAfter(ctx, o, release): carry entry o falls at or after its release (absolute frame).
pub fn falls_after<L: Lanes>(ctx: &FreeCtx<L>, o: &Value, release: f64) -> bool {
	let m = mapper(ctx);
	falls_of(o).iter().any(|fl| m(get(fl, "at").as_f64().unwrap_or(f64::NAN)) >= release)
}

/// One planned fall as fallPlans gives it: { t0, land, end, h, support, top }.
#[derive(Clone, Debug, PartialEq)]
pub struct FallRow {
	pub t0: f64,
	pub land: f64,
	pub end: f64,
	pub h: f64,
	pub support: Option<String>,
	pub top: f64,
}

/// fallPlans(ctx, id): the falls of entry `id` as planned under the current time map, for readers (timeline, tests).
pub fn fall_plans<L: Lanes>(ctx: &FreeCtx<L>, id: &str) -> Vec<FallRow> {
	let o = get(get(ctx.spec, "objects"), id);
	if !is_free(o) {
		return Vec::new();
	}
	free_pose_at(ctx, id, f64::INFINITY);
	timeline_of(ctx, id, o, "all", None, None)
		.iter()
		.filter_map(|e| match e {
			Event::Fall { plan, .. } => plan.borrow().as_ref().map(|p| FallRow { t0: p.t0, land: p.land, end: p.end, h: p.h, support: p.support.clone(), top: p.top }),
			_ => None,
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn free_entries() {
		for (s, want) in [(r#"{"keys":[]}"#, true), (r#"{"fall":{"at":3}}"#, true), (r#"{"prop":"p","fall":{"at":3}}"#, false), (r#"{"visible":1}"#, false), ("[1]", false)] {
			assert_eq!(is_free(&parse(s).unwrap()), want, "{s}");
		}
	}

	#[test]
	fn boxes_and_landing() {
		let scene = parse(r#"{"objects":{"table":{"pos":[0,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.5,0.4,0.5]},"can":{"pos":[0.1,1.5,0],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.03,0.06,0.03]}}}"#).unwrap();
		let table = BoxPose::of(get(get(&scene, "objects"), "table"));
		assert_eq!(top_of(&table), 0.8);
		assert!(under(&table, [0.4, 3.0, -0.4]) && !under(&table, [0.6, 0.0, 0.0]));
		let spec = parse(r#"{"objects":{"can":{"fall":{"at":0}}}}"#).unwrap();
		let start = pose_of(get(get(&scene, "objects"), "can"));
		let land = landing_of(&spec, &scene, "can", &start, None);
		assert_eq!(land.support.as_deref(), Some("table"));
		assert!((land.h - 0.7).abs() < 1e-12 && land.top == 0.8);
		// a table moved by the spec holds nothing up
		let moving = parse(r#"{"objects":{"can":{"fall":{"at":0}},"table":{"keys":[]}}}"#).unwrap();
		assert_eq!(landing_of(&moving, &scene, "can", &start, None).support, None);
	}
}
