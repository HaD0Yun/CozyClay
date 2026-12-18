//! fix/ext `Host` for `FixRun`: the fixes on the running compile (compile.js engine) and the QA, body, anchor and
//! object-pose functions they call; `apply_fixes` is what compiler/seam `Env::apply_fixes` calls (group seam-qa).
//!
//! The JS fixes work on compile.js's `out` itself. Here the fixes hold their own take (fix/take.rs `Out`, a mirror of the
//! fields they read and write) and the compiler holds `compiler::compile::Out`. The take is the one the fixes change;
//! before the compile is read (a solve, a rebake, QA, an anchor, an object's pose) what the take holds is written into
//! the compile (`FixRun::put`), and after a solve or a rebake what the compile made is read back into the take
//! (`FixRun::take_back`):
//! - the frames: a take frame keeps the compiler's solved frame (`Solved::ext`), so a frame the fixes moved back (a
//!   snapshot, a saved frame) is that same frame again in the compile;
//! - the baked channels (fixes edit them in place), the keys, the time map, the levers (ctx.push, swivel, skinPush,
//!   fkArm, written before each solve: compiler/pose.rs reads them there);
//! - what else a snapshot of the JS out and ctx keeps: the bake's layers (auto, busy, idle, the object tracks) and the
//!   maps the solve fills (sockets, supports, rims, socketTurns, graspPlans), in the take's `ext` (`Kept`);
//! - out.flightPops, flightMoved, flightRuns, selfKeys, which the compile has no field for: kept per compile in this
//!   thread (`flight_of`), found by the compile's keys (an `Rc` the compile owns while it lives).
//! out.timeMap is held in the compile as the take's `TimeMap` (`map_time` reads it).
#![allow(unused_variables)]
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::{Rc, Weak};

use cc_doc::Value;

use super::conv::{b_frame, diag_js, fix_sk, js_of, qa_frame, qa_pose, value_of};
use super::Compiled;
use crate::js::JsVal;
use crate::v3::compiler::channels::{Baked, Key as CKey};
use crate::v3::compiler::compile::{entries as js_entries, Engine, Out as CompileOut, Solved as CSolved, Tracks};
use crate::v3::compiler::pose::Ch;
use crate::v3::compiler::seam::TimeMap as CTimeMap;
use crate::v3::compiler::socket_grip::GraspPlan;
use crate::v3::compiler::support_hold::Support;
use crate::v3::fix::ext::*;
use crate::v3::fix::take::{self as ft, Ctx, Frame, FkArm, Key, ObjBox, Out, Pop, SelfKey, Sides, Solved};
use crate::v3::qa::host as qh;
use crate::v3::qa::index::QaOpts;
use crate::v3::qa::seam_b as qb;

// ---- what the compile keeps of the take ----

/// out.timeMap?.(f): the take's time map the compile holds (None: no map).
pub fn map_time(out: &CompileOut, f: f64) -> Option<f64> {
	out.time_map.borrow().as_ref().and_then(|m| m.downcast_ref::<ft::TimeMap>()).map(|m| m.at(f))
}

/// The fields the fixes leave on out that the compile has none for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flight {
	pub pops: Option<Vec<(String, Pop)>>,
	pub moved: Option<Vec<(String, Vec<(i64, V3)>)>>,
	pub runs: Option<Vec<(i64, i64)>>,
	pub self_keys: Option<Vec<SelfKey>>,
}

thread_local! {
	static FLIGHTS: RefCell<Vec<(Weak<Vec<CKey>>, Rc<Flight>)>> = const { RefCell::new(Vec::new()) };
}

/// out.flightPops, flightMoved, flightRuns and selfKeys of a compile, as its fixes left them (None: no fix set one).
pub fn flight_of(out: &CompileOut) -> Option<Rc<Flight>> {
	let keys = out.keys.borrow().clone();
	FLIGHTS.with(|t| t.borrow().iter().find(|(k, _)| std::ptr::eq(k.as_ptr(), Rc::as_ptr(&keys))).map(|(_, f)| f.clone()))
}

fn set_flight(out: &CompileOut, f: Flight) {
	let keys = out.keys.borrow().clone();
	FLIGHTS.with(|t| {
		let mut t = t.borrow_mut();
		t.retain(|(k, _)| k.strong_count() > 0 && !std::ptr::eq(k.as_ptr(), Rc::as_ptr(&keys)));
		if f != Flight::default() {
			t.push((Rc::downgrade(&keys), Rc::new(f)));
		}
	});
}

/// What the take keeps of the compile besides fix/'s fields: a snapshot of the JS out and ctx (fix/index.js snapshot)
/// keeps these with it. `id` names the reading: the compile holds the one `FixRun` last wrote or read.
#[derive(Clone)]
pub struct Kept {
	id: u64,
	keys: Rc<Vec<CKey>>,
	/// the baked channels' order (the take holds them by name)
	names: Rc<Vec<String>>,
	auto: Option<JsVal>,
	busy: [Option<Vec<f64>>; 2],
	idle: Option<Vec<Option<crate::v3::compiler::idle::IdleFrame>>>,
	tracks: Option<Rc<Tracks>>,
	sockets: HashMap<String, Option<JsVal>>,
	supports: HashMap<String, Support>,
	rims: Vec<(String, (V3, V3))>,
	grasp_plans: HashMap<String, Option<GraspPlan>>,
	socket_turns: HashMap<String, Option<M3>>,
}

thread_local! {
	static READINGS: Cell<u64> = const { Cell::new(0) };
}

fn next_reading() -> u64 {
	READINGS.with(|c| {
		c.set(c.get() + 1);
		c.get()
	})
}

impl Kept {
	fn of(out: &CompileOut) -> Kept {
		let ctx = &out.ctx;
		Kept {
			id: next_reading(),
			keys: out.keys.borrow().clone(),
			names: Rc::new(out.baked.borrow().names().to_vec()),
			auto: out.auto.borrow().clone(),
			busy: ctx.busy.borrow().clone(),
			idle: ctx.idle.borrow().clone(),
			tracks: ctx.tracks.borrow().clone(),
			sockets: ctx.sockets.borrow().clone(),
			supports: ctx.supports.borrow().clone(),
			rims: ctx.rims.borrow().clone(),
			grasp_plans: ctx.grasp_plans.borrow().clone(),
			socket_turns: ctx.socket_turns.borrow().clone(),
		}
	}
	fn put(&self, out: &CompileOut) {
		let ctx = &out.ctx;
		*out.keys.borrow_mut() = self.keys.clone();
		*out.auto.borrow_mut() = self.auto.clone();
		*ctx.busy.borrow_mut() = self.busy.clone();
		*ctx.idle.borrow_mut() = self.idle.clone();
		*ctx.tracks.borrow_mut() = self.tracks.clone();
		*ctx.sockets.borrow_mut() = self.sockets.clone();
		*ctx.supports.borrow_mut() = self.supports.clone();
		*ctx.rims.borrow_mut() = self.rims.clone();
		*ctx.grasp_plans.borrow_mut() = self.grasp_plans.clone();
		*ctx.socket_turns.borrow_mut() = self.socket_turns.clone();
	}
	/// The maps the solve fills, read again after one.
	fn after_solve(&self, out: &CompileOut) -> Kept {
		let ctx = &out.ctx;
		Kept {
			id: next_reading(),
			sockets: ctx.sockets.borrow().clone(),
			supports: ctx.supports.borrow().clone(),
			rims: ctx.rims.borrow().clone(),
			grasp_plans: ctx.grasp_plans.borrow().clone(),
			socket_turns: ctx.socket_turns.borrow().clone(),
			..self.clone()
		}
	}
}

// ---- conversions between the take's and the compile's shapes ----

fn fkey(f: f64) -> u64 {
	(f + 0.0).to_bits()
}

/// A take frame of a compiler frame: it keeps the compiler's frame in `ext`.
fn take_frame(s: &Rc<CSolved>) -> Rc<Frame> {
	let ext: Rc<dyn Any> = s.clone();
	Rc::new(Frame { s: Solved { p: s.s.p.clone(), ext: Some(ext) }, diag: value_of(&diag_js(&s.diag)), c: value_of(&s.c.to_js()) })
}

/// The compiler's frame a take frame came from.
fn solved_of(fr: &Frame) -> Option<Rc<CSolved>> {
	fr.s.ext.clone().and_then(|e| e.downcast::<CSolved>().ok())
}

fn solved(s: &Solved) -> Rc<CSolved> {
	s.ext.clone().and_then(|e| e.downcast::<CSolved>().ok()).unwrap_or_else(|| panic!("a fix's frame holds no solved pose"))
}

fn take_key(k: &CKey) -> Key {
	let mut rest = Value::Obj(Vec::new());
	if let Some(step) = &k.step {
		rest.set("step", Value::Arr(step.iter().map(|x| Value::str(x.clone())).collect()));
	}
	Key { f: k.f, set: value_of(&k.set.to_js()), src: k.src.clone(), fill: k.fill, rest }
}

fn compile_key(k: &Key) -> CKey {
	let mut v = Value::obj(vec![("f", Value::Num(k.f)), ("set", k.set.clone())]);
	for (name, x) in ft::fields(Some(&k.rest)) {
		v.set(name, x.clone());
	}
	if let Some(src) = &k.src {
		v.set("src", Value::str(src.clone()));
	}
	if k.fill {
		v.set("fill", Value::Bool(true));
	}
	CKey::from_js(&js_of(&v))
}

fn ch_value(c: &Ch) -> Value {
	value_of(&c.to_js())
}

fn take_baked(b: &Baked) -> BTreeMap<String, Vec<Value>> {
	b.iter().map(|(k, v)| (k.clone(), v.iter().map(ch_value).collect())).collect()
}

/// The same value in the two shapes (a NaN equals a NaN).
fn same(v: &Value, c: &Ch) -> bool {
	let eq = |a: f64, b: f64| a.to_bits() == b.to_bits() || a == b;
	match (v, c) {
		(Value::Num(a), Ch::Num(b)) => eq(*a, *b),
		(Value::Arr(a), Ch::Vec(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.as_f64().is_some_and(|x| eq(x, *y))),
		(Value::Obj(a), Ch::Map(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|((k, x), (l, y))| k == l && x.as_f64().is_some_and(|x| eq(x, *y))),
		_ => false,
	}
}

fn scene_of(scene: &Value) -> ft::Scene {
	let people = ft::fields(scene.get("people")).iter().map(|(id, p)| (id.clone(), ft::Person { names: ft::list(p.get("names")).iter().filter_map(|n| n.as_str().map(String::from)).collect() })).collect();
	let objects = ft::fields(scene.get("objects"))
		.iter()
		.map(|(id, o)| (id.clone(), ft::SceneObject { half: o.get("half").and_then(ft::v3), ancestors: ft::list(o.get("ancestors")).iter().filter_map(|n| n.as_str().map(String::from)).collect() }))
		.collect();
	ft::Scene { people, objects }
}

fn sides_of<T: Copy, U>(m: &[HashMap<u64, T>; 2], to: impl Fn(T) -> U) -> Sides<U> {
	let side = |h: &HashMap<u64, T>| h.iter().map(|(k, v)| (f64::from_bits(*k) as i64, to(*v))).collect();
	Sides { l: side(&m[0]), r: side(&m[1]) }
}

fn maps_of<T, U: Copy>(s: &Sides<T>, to: impl Fn(&T) -> U) -> [HashMap<u64, U>; 2] {
	let side = |m: &BTreeMap<i64, T>| m.iter().map(|(f, v)| (fkey(*f as f64), to(v))).collect();
	[side(&s.l), side(&s.r)]
}

fn qa_box(b: &ObjBox) -> qh::ObjBox {
	qh::ObjBox { pos: b.pos, r: b.r, half: b.half, ignore: b.ignore }
}

fn obj_box(b: &JsVal) -> ObjBox {
	let v = value_of(b);
	ObjBox {
		pos: v.get("pos").and_then(ft::v3).unwrap_or([f64::NAN; 3]),
		r: v.get("R").and_then(qh::m3x3).unwrap_or([[f64::NAN; 3]; 3]),
		half: v.get("half").and_then(ft::v3),
		ignore: ft::truthy(v.get("ignore")),
		carried: ft::truthy(v.get("carried")),
	}
}

fn fail<T>(e: String) -> T {
	panic!("{e}")
}

// ---- the fixes' host ----

/// The fixes' host over a compile in progress: the compiler's engine, and which reading of the take the compile holds.
pub struct FixRun<'a> {
	pub engine: &'a dyn Engine,
	/// the `Kept` id the compile holds
	held: Cell<u64>,
	/// the compile read as QA reads it, while the take is what was written
	view: RefCell<Option<Rc<Compiled<&'a CompileOut>>>>,
	/// the qa skeleton (the rig does not change while the fixes run)
	sk: Rc<qh::Skeleton>,
}

impl<'a> FixRun<'a> {
	pub fn new(engine: &'a dyn Engine) -> FixRun<'a> {
		let sk = Rc::new(super::conv::qa_skeleton(&engine.out().ctx.sk));
		FixRun { engine, held: Cell::new(0), view: RefCell::new(None), sk }
	}
	fn out(&self) -> &'a CompileOut {
		self.engine.out()
	}

	/// The take written into the compile (everything but the levers). True when something changed.
	fn put(&self, t: &Out<Kept>) -> bool {
		let out = self.out();
		let mut changed = false;
		if t.ext.id != self.held.get() {
			t.ext.put(out);
			self.held.set(t.ext.id);
			changed = true;
		}
		// frames
		{
			let mut fr = out.frames.borrow_mut();
			if fr.len() != t.frames.len() {
				fr.resize(t.frames.len(), None);
				changed = true;
			}
			for (i, f) in t.frames.iter().enumerate() {
				let s = solved_of(f);
				let same = match (&fr[i], &s) {
					(Some(a), Some(b)) => Rc::ptr_eq(a, b),
					(None, None) => true,
					_ => false,
				};
				if !same {
					fr[i] = s;
					changed = true;
				}
			}
		}
		// baked channels: the kept order, then the channels a fix added
		{
			let cur = out.baked.borrow().clone();
			let differs = cur.names().len() != t.baked.len()
				|| t.baked.iter().any(|(k, vals)| match cur.get(k) {
					Some(c) => c.len() != vals.len() || vals.iter().zip(c).any(|(v, c)| !same(v, c)),
					None => true,
				});
			if differs {
				let mut b = Baked::default();
				let named: BTreeSet<&String> = t.ext.names.iter().collect();
				let order = t.ext.names.iter().filter(|k| t.baked.contains_key(*k)).chain(t.baked.keys().filter(|k| !named.contains(k)));
				for k in order {
					b.set(k, t.baked[k].iter().map(|v| Ch::from_js(&js_of(v))).collect());
				}
				*out.baked.borrow_mut() = Rc::new(b);
				changed = true;
			}
		}
		// the time map
		{
			let now = out.time_map.borrow().as_ref().and_then(|m| m.downcast_ref::<ft::TimeMap>().cloned());
			if now != t.time_map {
				*out.time_map.borrow_mut() = t.time_map.clone().map(|m| -> CTimeMap { Rc::new(m) });
				changed = true;
			}
		}
		let flight = Flight { pops: t.flight_pops.clone(), moved: t.flight_moved.clone(), runs: t.flight_runs.clone(), self_keys: t.self_keys.clone() };
		if flight_of(out).map(|f| *f != flight).unwrap_or(flight != Flight::default()) {
			set_flight(out, flight);
			changed = true;
		}
		if changed {
			*self.view.borrow_mut() = None;
		}
		changed
	}

	/// The levers into out.ctx (compiler/pose.rs reads them on the next solve).
	fn put_levers(&self, t: &Out<Kept>) {
		let ctx = &self.out().ctx;
		*ctx.push.borrow_mut() = maps_of(&t.ctx.push, |v| *v);
		*ctx.swivel.borrow_mut() = maps_of(&t.ctx.swivel, |v| *v);
		*ctx.skin_push.borrow_mut() = maps_of(&t.ctx.skin_push, |v| *v);
		*ctx.fk_arm.borrow_mut() = maps_of(&t.ctx.fk_arm, |v| (v.out, v.bend));
	}

	/// The frames the compile solved, read back into the take.
	fn take_frames(&self, t: &mut Out<Kept>) {
		let fr = self.out().frames.borrow();
		t.frames.resize_with(fr.len(), || Rc::new(Frame { s: Solved { p: Vec::new(), ext: None }, diag: Value::Obj(Vec::new()), c: Value::Obj(Vec::new()) }));
		for (i, s) in fr.iter().enumerate() {
			if let Some(s) = s {
				if !solved_of(&t.frames[i]).is_some_and(|x| Rc::ptr_eq(&x, s)) {
					t.frames[i] = take_frame(s);
				}
			}
		}
	}

	/// The compile as QA reads it, holding the take.
	fn view(&self, t: &Out<Kept>) -> Rc<Compiled<&'a CompileOut>> {
		self.put(t);
		let mut v = self.view.borrow_mut();
		v.get_or_insert_with(|| Rc::new(Compiled::of(self.out()))).clone()
	}
}

/// The take as fix/ holds it, read from the compile.
fn take_of(out: &CompileOut) -> Out<Kept> {
	let ctx = &out.ctx;
	let frames: Vec<Rc<Frame>> = out
		.frames
		.borrow()
		.iter()
		.map(|s| match s {
			Some(s) => take_frame(s),
			None => Rc::new(Frame { s: Solved { p: Vec::new(), ext: None }, diag: Value::Obj(Vec::new()), c: Value::Obj(Vec::new()) }),
		})
		.collect();
	let flight = flight_of(out).map(|f| (*f).clone()).unwrap_or_default();
	Out {
		ctx: Ctx {
			sk: Rc::new(fix_sk(&ctx.sk)),
			spec: Rc::new(value_of(&ctx.spec)),
			scene: Rc::new(scene_of(&value_of(&ctx.scene))),
			push: sides_of(&ctx.push.borrow(), |v| v),
			swivel: sides_of(&ctx.swivel.borrow(), |v| v),
			skin_push: sides_of(&ctx.skin_push.borrow(), |v| v),
			fk_arm: sides_of(&ctx.fk_arm.borrow(), |(o, b)| FkArm { out: o, bend: b }),
		},
		fps: Some(out.fps),
		frame_count: out.frame_count,
		f0: out.f0 as i64,
		frames,
		baked: take_baked(&out.baked.borrow()),
		keys: out.keys.borrow().iter().map(take_key).collect(),
		time_map: out.time_map.borrow().as_ref().and_then(|m| m.downcast_ref::<ft::TimeMap>().cloned()),
		flight_pops: flight.pops,
		flight_moved: flight.moved,
		flight_runs: flight.runs,
		self_keys: flight.self_keys,
		bake: ft::next_bake(),
		clasps: RefCell::new(None),
		ext: Kept::of(out),
	}
}

/// applyFixes(out, fix, engine, { whole, repair }) on the compiler's out: the take as fix/ holds it is read from `out`,
/// the fixes run on it through `FixRun`, the levers they set are written back to out.ctx and out.fixed is answered.
pub fn apply_fixes(out: &crate::v3::compiler::compile::Out, fix: &crate::js::JsVal, engine: &dyn crate::v3::compiler::compile::Engine, whole: bool, repair: bool) -> crate::v3::compiler::pose::Res<crate::js::JsVal> {
	let opts = crate::v3::fix::fix_options(Some(&value_of(fix)));
	let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
		let mut take = take_of(out);
		let mut run = FixRun::new(engine);
		run.held.set(take.ext.id);
		let fixed = crate::v3::fix::apply_fixes(&mut take, &opts, &mut run, crate::v3::fix::Opts { whole, repair });
		// the compile is the take the fixes leave
		run.put(&take);
		run.put_levers(&take);
		fixed
	}));
	match ran {
		Ok(fixed) => Ok(js_of(&fixed)),
		Err(e) => Err(e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "applyFixes failed".into())),
	}
}

fn qa_sk_ref<'r>(run: &'r FixRun<'_>) -> &'r qh::Skeleton {
	&run.sk
}

impl crate::v3::fix::ext::Host for FixRun<'_> {
	type X = Kept;
	type Body = std::rc::Rc<crate::v3::body::Body>;
	type Qa = crate::v3::qa::index::QaResult;
	fn solve(&mut self, out: &mut Out<Self::X>, frames: &[i64]) {
		self.put(out);
		self.put_levers(out);
		let fs: Vec<usize> = frames.iter().filter(|f| **f >= 0).map(|f| *f as usize).collect();
		self.engine.solve(&fs).unwrap_or_else(fail);
		self.take_frames(out);
		out.ext = out.ext.after_solve(self.out());
		self.held.set(out.ext.id);
		*self.view.borrow_mut() = None;
	}
	fn rebake(&mut self, out: &mut Out<Self::X>, keys: Vec<Key>) {
		self.put(out);
		let ck: Vec<CKey> = keys.iter().map(compile_key).collect();
		self.engine.rebake(ck).unwrap_or_else(fail);
		let o = self.out();
		out.keys = keys;
		out.baked = take_baked(&o.baked.borrow());
		out.ext = Kept::of(o);
		self.held.set(out.ext.id);
		*self.view.borrow_mut() = None;
		// the flight fields stay the take's: the compile's new keys name none yet
		self.put(out);
	}
	fn all(&self, out: &Out<Self::X>) -> Vec<i64> {
		self.engine.all().into_iter().map(|f| f as i64).collect()
	}
	fn objects_at(&self, out: &Out<Self::X>, i: i64) -> Vec<(String, ObjBox)> {
		self.put(out);
		match self.out().obstacles_at(i as f64).unwrap_or_else(fail) {
			Some(all) => js_entries(&all).into_iter().map(|(id, b)| (id, obj_box(&b))).collect(),
			None => Vec::new(),
		}
	}
	fn object_hand(&self, out: &Out<Self::X>, id: &str, f: i64) -> bool {
		self.put(out);
		self.out().object_hand(id, f as f64).unwrap_or_else(fail).is_some()
	}
	fn run_motion_qa(&self, out: &Out<Self::X>, spec: &Value) -> Self::Qa {
		let v = self.view(out);
		crate::v3::qa::index::run_motion_qa(qa_sk_ref(self), &*v, &js_of(spec), &QaOpts { explain: false, user_spec: None })
	}
	fn no_worse(&self, a: &Self::Qa, b: &Self::Qa) -> bool {
		crate::v3::qa::verdict::no_worse(Some(a), Some(b))
	}
	fn compare_qa(&self, a: &Self::Qa, b: &Self::Qa) -> Verdict {
		let v = crate::v3::qa::verdict::compare_qa(Some(a), Some(b));
		Verdict { sev: v.sev, problems: [v.problems[0] as f64, v.problems[1] as f64] }
	}
	fn group_key(&self, g: &QaGroup) -> String {
		crate::v3::qa::severity::group_key(&g.kind, &g.subject)
	}
	fn air_runs(&self, out: &Out<Self::X>, supports: &[Value]) -> Vec<(i64, i64)> {
		let v = self.view(out);
		crate::v3::qa::style::air_runs(&*v, &js_of(&Value::Arr(supports.to_vec())), true)
	}
	fn speed_excess(&self, out: &Out<Self::X>, lim: Option<&Value>, limits: &Value) -> Vec<f64> {
		let v = self.view(out);
		crate::v3::qa::style::speed_excess(qa_sk_ref(self), &*v, &lim.map(js_of).unwrap_or(JsVal::Undef), &js_of(limits))
	}
	fn missing_fall(&self, out: &Out<Self::X>, a: i64, b: i64) -> f64 {
		let v = self.view(out);
		crate::v3::qa::style::missing_fall(&*v, a, b)
	}
	fn is_pop(&self, k: &Kin, f: usize, floor: f64) -> bool {
		let k = crate::v3::qa::style::Kin { j: "", core: false, v: Vec::new(), a: k.a.clone(), big_a: k.acc.clone() };
		crate::v3::qa::style::is_pop(&k, f, floor)
	}
	fn pop_checks(&self, out: &Out<Self::X>, frames: &[Rc<Frame>], limits: &Value) -> Vec<(String, String, i64, f64, f64)> {
		let frames: Vec<qb::Frame> = frames.iter().map(|f| b_frame(&solved(&f.s))).collect();
		let mut got = Vec::new();
		crate::v3::qa::style::pop_checks(qa_sk_ref(self), &frames, &js_of(limits), &mut |k: &str, m: String, f: i64, v: f64, l: f64| got.push((k.to_string(), m, f, v, l)));
		got
	}
	fn flights(&self, out: &Out<Self::X>, runs: &[(i64, i64)]) -> Vec<(i64, i64)> {
		let v = self.view(out);
		let runs: Vec<(usize, usize)> = runs.iter().map(|(a, b)| (*a as usize, *b as usize)).collect();
		crate::v3::qa::flight_checks::flights(&*v, &runs).into_iter().map(|(a, b)| (a as i64, b as i64)).collect()
	}
	fn falling_runs(&self, out: &Out<Self::X>, runs: &[(i64, i64)]) -> Vec<(i64, i64)> {
		let v = self.view(out);
		let runs: Vec<(usize, usize)> = runs.iter().map(|(a, b)| (*a as usize, *b as usize)).collect();
		crate::v3::qa::flight_checks::falling_runs(&*v, &runs).into_iter().map(|(a, b)| (a as i64, b as i64)).collect()
	}
	fn pops_of(&self, out: &Out<Self::X>) -> Vec<(String, Pop)> {
		let v = self.view(out);
		crate::v3::qa::flight_checks::pops_of(&*v).into_iter().map(|(k, i)| (k, Pop { kind: i.kind, msg: i.msg, frame: i.frame, value: i.value, limit: i.limit })).collect()
	}
	fn run_drift(&self, out: &Out<Self::X>, a: i64, b: i64) -> f64 {
		let v = self.view(out);
		crate::v3::qa::flight_checks::run_drift(&*v, a as usize, b as usize)
	}
	fn world_checks(&self, out: &Out<Self::X>, i: i64, objs: &[(String, ObjBox)], limits: &Value, allow: Option<&Value>) -> Vec<(String, String, f64)> {
		let fr = qa_frame(&solved(&out.frames[i as usize].s));
		let objs: Vec<(String, qh::ObjBox)> = objs.iter().map(|(id, b)| (id.clone(), qa_box(b))).collect();
		let mut got = Vec::new();
		let allow = allow.cloned().unwrap_or(Value::Null);
		crate::v3::qa::checks::world_checks(qa_sk_ref(self), &fr, i, &objs, limits, &allow, &mut |k: &str, m: String, _f: i64, v: f64, _l: f64| got.push((k.to_string(), m, v)));
		got
	}
	fn object_checks(&self, out: &Out<Self::X>) -> Vec<Issue> {
		let v = self.view(out);
		let spec = js_of(out.spec());
		crate::v3::qa::object_checks::object_checks(qa_sk_ref(self), &*v, &spec).into_iter().map(|i| Issue { kind: i.kind, msg: i.msg, frame: i.frame, value: i.value }).collect()
	}
	/// peopleChecks(sk, { ctx, f0, frames }, checks) on a window of out.frames: it reads each frame alone, so it runs on the
	/// take and keeps the window's issues, numbered in the window.
	fn people_checks(&self, out: &Out<Self::X>, ctx: &Ctx, f0: i64, frames: &[Rc<Frame>], checks: &Value) -> Vec<Issue> {
		let v = self.view(out);
		let a = f0 - out.f0;
		let n = frames.len() as i64;
		crate::v3::qa::people_checks::people_checks(qa_sk_ref(self), &*v, &js_of(checks))
			.into_iter()
			.filter(|i| i.frame >= a && i.frame < a + n)
			.map(|i| Issue { kind: i.kind, msg: i.msg, frame: i.frame - a, value: i.value })
			.collect()
	}
	fn goal_checks(&self, out: &Out<Self::X>, goals: &Value) -> Vec<(String, bool)> {
		let v = self.view(out);
		crate::v3::qa::goals::goal_checks(&*v, ft::list(Some(goals))).1.into_iter().map(|r| (r.name, r.ok)).collect()
	}
	fn person_capsules(&self, out: &Out<Self::X>, id: &str, f: i64) -> Vec<(String, V3, V3, f64)> {
		let v = self.view(out);
		let p = js_of(qh::get(qh::get(v.scene_value(), "people"), id));
		crate::v3::qa::people_checks::person_capsules(&*v, &p, f)
	}
	fn apart_of(&self, out: &Out<Self::X>, id: &str) -> f64 {
		let scene = value_of(&self.out().ctx.scene);
		crate::v3::qa::people_checks::apart_of(&js_of(qh::get(qh::get(&scene, "people"), id)))
	}
	fn capsules_for(&self, out: &Out<Self::X>) -> Vec<(String, String, String, f64)> {
		crate::v3::qa::geometry::capsules_for(qa_sk_ref(self))
	}
	fn seg_points(&self, a: V3, b: V3, n: usize) -> Vec<V3> {
		crate::v3::qa::geometry::seg_points(a, b, n)
	}
	fn sd_box(&self, p: V3, b: &ObjBox) -> f64 {
		crate::v3::qa::geometry::sd_box(p, &qa_box(b))
	}
	fn box_normal(&self, p: V3, b: &ObjBox) -> V3 {
		crate::v3::qa::geometry::box_normal(p, &qa_box(b))
	}
	fn seg_dist(&self, p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
		crate::v3::qa::geometry::seg_dist(p1, q1, p2, q2)
	}
	fn head_depth(&self, out: &Out<Self::X>, s: &Solved, p: V3) -> f64 {
		crate::v3::qa::geometry::head_depth(qa_sk_ref(self), &qa_pose(&solved(s).s), p)
	}
	fn sole_points(&self, out: &Out<Self::X>, s: &Solved, side: &str) -> Sole {
		let x = crate::v3::qa::geometry::sole_points(qa_sk_ref(self), &qa_pose(&solved(s).s), side);
		Sole { heel: x.heel, ball: x.ball, tip: x.tip }
	}
	fn ground_sole(&self, out: &Out<Self::X>, i: i64, side: &str) -> Sole {
		let v = self.view(out);
		let x = crate::v3::qa::ground::ground_sole(&*v, i as usize, side).sole;
		Sole { heel: x.heel, ball: x.ball, tip: x.tip }
	}
	fn ground_y(&self, out: &Out<Self::X>, i: i64, p: V3) -> f64 {
		let v = self.view(out);
		crate::v3::qa::ground::ground_y(&*v, i as usize, p)
	}
	fn foot_probes(&self, out: &Out<Self::X>, s: &Solved, side: &str) -> Vec<V3> {
		crate::v3::qa::foot_checks::foot_probes(qa_sk_ref(self), &qa_pose(&solved(s).s), side)
	}
	fn foot_depths(&self, probes: &[V3], b: &ObjBox) -> FootDepth {
		let d = crate::v3::qa::foot_checks::foot_depths(probes, &qa_box(b));
		FootDepth { side: d.side, top: d.top, side_at: d.side_at.unwrap_or([f64::NAN; 3]) }
	}
	fn region_of(&self, out: &Out<Self::X>, b: usize) -> String {
		crate::v3::qa::body_checks::region_of(qa_sk_ref(self), b)
	}
	fn body_centre(&self, out: &Out<Self::X>, s: &Solved) -> V3 {
		crate::v3::qa::com::body_centre(qa_sk_ref(self), &qa_pose(&solved(s).s))
	}
	fn ballistic_arc(&self, y: &[f64], a: i64, b: i64, g: f64, max_fix: f64) -> Option<Vec<f64>> {
		crate::v3::qa::ballistic::ballistic_arc(y, a, b, g, max_fix).map(|x| x.delta)
	}
	fn momentum_of(&self, out: &Out<Self::X>, i: i64, fps: f64) -> Option<(V3, M3)> {
		let v = self.view(out);
		crate::v3::qa::inertia::momentum_of(qa_sk_ref(self), v.b_frames(), i, fps).map(|m| (m.l, m.j))
	}
	fn rotation_vector(&self, r: M3) -> V3 {
		crate::v3::qa::inertia::rotation_vector(r)
	}
	fn body_for(&self, out: &Out<Self::X>) -> Option<Self::Body> {
		crate::v3::body::body_for(&self.out().ctx.sk)
	}
	fn body_skip(&self, body: &Self::Body, b: usize) -> Vec<usize> {
		body.skip.get(&b).map(|s| s.iter().copied().collect()).unwrap_or_default()
	}
	fn body_normal(&self, body: &Self::Body, s: &Solved, p: V3, skip: &[usize]) -> Option<V3> {
		let set: BTreeSet<usize> = skip.iter().copied().collect();
		crate::v3::body::body_normal(body, &solved(s).s, p, Some(&set), 0.01)
	}
	fn limb_depth(&self, body: &Self::Body, out: &Out<Self::X>, s: &Solved, b: usize) -> LimbDepth {
		let d = crate::v3::body::limb_depth(body, &self.out().ctx.sk, &solved(s).s, b);
		LimbDepth { into: d.into, depth: d.depth, p: d.p.unwrap_or([f64::NAN; 3]) }
	}
	fn segment_depth(&self, body: &Self::Body, out: &Out<Self::X>, s: &Solved, bone: usize, a: V3, b: V3) -> f64 {
		crate::v3::body::segment_depth(body, &self.out().ctx.sk, &solved(s).s, bone, a, b)
	}
	fn body_distance(&self, body: &Self::Body, s: &Solved, p: V3, skip: &[usize]) -> (i64, f64) {
		let set: BTreeSet<usize> = skip.iter().copied().collect();
		let (d, bone) = crate::v3::body::body_distance(body, &solved(s).s, p, Some(&set));
		(bone, d)
	}
	fn axis_end(&self, out: &Out<Self::X>, b: usize) -> usize {
		crate::v3::body::axis_end(&self.out().ctx.sk, b).unwrap_or_else(|| panic!("Cannot read properties of undefined (axisEnd of bone {b})"))
	}
	/// resolveAnchor(ctx, name, s, { ...diag, frame: f }, c); a throw reads as no point.
	fn resolve_anchor(&self, out: &Out<Self::X>, name: &str, frame: &Frame, f: i64) -> Option<V3> {
		self.put(out);
		let s = solved(&frame.s);
		let mut diag = s.diag.clone();
		diag.frame = Some(f as f64);
		crate::v3::compiler::anchors::resolve_anchor(self.out(), name, &s.s, &diag, &s.c, None).ok()
	}
	fn arm_reach(&self, out: &Out<Self::X>, k: &str) -> f64 {
		crate::v3::compiler::anchors::arm_reach(&self.out().ctx.sk, k)
	}
	fn root_pose_at(&self, out: &Out<Self::X>, id: &str, f: i64) -> Option<(V3, M3)> {
		let v = self.view(out);
		crate::v3::object_pose::root_pose_at(&*v, id, f as f64, None).unwrap_or_else(fail).map(|p| (p.pos, p.r))
	}
	fn span_of(&self, out: &Out<Self::X>, o: &Value) -> (i64, i64) {
		let v = self.view(out);
		let (a, b) = crate::v3::object_pose::span_of(&*v, o);
		(a as i64, b as i64)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::compiler::pose::Res;
	use crate::v3::fix::ext::Host;

	struct Eng<'a>(&'a CompileOut);
	impl Engine for Eng<'_> {
		fn rebake(&self, _: Vec<CKey>) -> Res<()> {
			Ok(())
		}
		fn solve(&self, _: &[usize]) -> Res<()> {
			Ok(())
		}
		fn all(&self) -> Vec<usize> {
			(0..self.0.frame_count).collect()
		}
		fn out(&self) -> &CompileOut {
			self.0
		}
	}

	#[test]
	fn the_take_mirrors_the_compile_and_writes_back() {
		let out = super::super::qa_out::bare_out(5);
		let mut take = take_of(&out);
		assert_eq!(take.frames.len(), 5);
		assert_eq!(take.keys.len(), 2);
		assert_eq!(compile_key(&take.keys[1]), out.keys.borrow()[1]);
		assert_eq!(take.baked["root"][2], ft::vv([0.0, 0.95, 0.2]));
		let eng = Eng(&out);
		let mut run = FixRun::new(&eng);
		run.held.set(take.ext.id);
		assert_eq!(run.all(&take), vec![0, 1, 2, 3, 4]);
		assert!(!run.put(&take), "an unchanged take changes nothing");
		// a lever and an edited channel reach the compile
		take.ctx.push.l.insert(2, [0.0, 0.1, 0.0]);
		take.ctx.fk_arm.r.insert(3, FkArm { out: 10.0, bend: 20.0 });
		run.put_levers(&take);
		assert_eq!(out.ctx.push.borrow()[0].get(&fkey(2.0)), Some(&[0.0, 0.1, 0.0]));
		assert_eq!(out.ctx.fk_arm.borrow()[1].get(&fkey(3.0)), Some(&(10.0, 20.0)));
		take.baked.get_mut("root").unwrap()[3] = ft::vv([0.0, 0.5, 0.3]);
		assert!(run.put(&take));
		assert_eq!(out.baked.borrow().v3_at("root", 3), Some([0.0, 0.5, 0.3]));
		// a frame moved back by a fix is the compile's own frame again
		let f1 = out.frames.borrow()[1].clone().unwrap();
		take.frames[4] = take.frames[1].clone();
		assert!(run.put(&take));
		assert!(Rc::ptr_eq(out.frames.borrow()[4].as_ref().unwrap(), &f1));
		// a time map and the flight fields
		take.time_map = Some(ft::TimeMap { passes: vec![vec![ft::Piece { cuts: vec![0.0, 4.0], t: vec![0.0, 2.0], stretch: 0.5 }]] });
		take.flight_runs = Some(vec![(1, 3)]);
		assert!(run.put(&take));
		assert_eq!(map_time(&out, 2.0), Some(1.0));
		assert_eq!(flight_of(&out).and_then(|f| f.runs.clone()), Some(vec![(1, 3)]));
		// a snapshot put back puts its reading back
		let snap = take.clone();
		run.solve(&mut take, &[2]);
		assert_ne!(take.ext.id, snap.ext.id);
		assert!(run.put(&snap));
		// geometry reads the take's poses
		let s = &take.frames[2].s;
		let c = run.body_centre(&take, s);
		assert!(c[1] > 0.5 && c[1] < 1.5 && (c[2] - 0.2).abs() < 0.2);
		assert_eq!(run.seg_points([0.0; 3], [1.0, 0.0, 0.0], 3).len(), 3);
		assert!(run.objects_at(&take, 0).is_empty());
		assert_eq!(run.region_of(&take, run.sk.ix("LeftHand")), crate::v3::qa::body_checks::region_of(&run.sk, run.sk.ix("LeftHand")));
		assert!(run.arm_reach(&take, "l") > 0.4);
		assert_eq!(run.axis_end(&take, run.sk.ix("LeftHand")), run.sk.ix("LeftHandMiddle1"));
		let b = ObjBox { pos: [0.0; 3], r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], half: Some([0.5, 0.5, 0.5]), ignore: false, carried: false };
		assert!((run.sd_box([0.0, 2.0, 0.0], &b) - 1.0).abs() < 1e-12);
		assert_eq!(run.group_key(&QaGroup { kind: "POP".into(), subject: "Hips accel".into(), severity: None }), crate::v3::qa::severity::group_key("POP", "Hips accel"));
	}
}
