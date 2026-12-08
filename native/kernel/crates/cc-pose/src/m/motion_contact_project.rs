//! Port of `src/motion/contact-project.js` (143 lines at 7ce50923), lane pose-collide.
//!
//! Contact projection for a Studio IK drag: the dragged target is moved out of the OTHER characters' capsules before
//! the chain solves toward it. One-sided (the blockers never move), a fixed pass count and order, no clock, no
//! randomness. The escape keeps the side the hand came from (toward `last_good` when the plain normal points away
//! from it). `ContactProjector` is the type the drag lane calls (`createContactProjector` answers it in the JS as
//! an object with `project()`).
#![allow(clippy::all)]
use crate::m::motion_fix_collisions::{closest_points_segment_segment, distance, jmax, jmin, lerp, normalize};
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::math;

const EPS: f64 = 1e-9;

/// A capsule `{ id, a, b, radius }`: a blocker, or one of the dragged limb's probe capsules.
#[derive(Clone, Debug, PartialEq)]
pub struct ContactCapsule {
	pub id: String,
	pub a: V3,
	pub b: V3,
	pub radius: f64,
}

impl ContactCapsule {
	/// From a JS-shaped record (characterBlockers' output, or a probe read).
	pub fn from_tval(v: &TVal) -> ContactCapsule {
		let num = |x: &TVal| match x {
			TVal::Num(n) => *n,
			TVal::Null => 0.0,
			_ => f64::NAN,
		};
		ContactCapsule { id: v.get("id").str().to_string(), a: trace::v3(v.get("a")), b: trace::v3(v.get("b")), radius: num(v.get("radius")) }
	}
}

/// `allow`: the depth (m) a probe may go into a blocker, for every pair or by a lookup (None = 0).
pub enum Allow {
	Depth(f64),
	Lookup(Box<dyn Fn(&str, &str) -> Option<f64>>),
}

/// What `project` answers: the moved target, whether a push happened, the depth left after the last pass.
#[derive(Clone, Debug, PartialEq)]
pub struct Projected {
	pub target: V3,
	pub contact: bool,
	pub depth: f64,
}

#[derive(Default, Clone, Copy)]
struct Best {
	depth: f64,
	reach: f64,
	probe: V3,
	blocker: V3,
}

enum Touch {
	/// The target is clean and so was the way there.
	Clean,
	/// The first substep that touches after a clean one, and the clean substep before it.
	Hit { at: V3, clean: V3 },
}

/// `createContactProjector({ blockers, allow, margin, passes, maxSteps })`.
pub struct ContactProjector {
	blockers: Vec<ContactCapsule>,
	allow: Allow,
	margin: f64,
	passes: f64,
	max_steps: f64,
	thinnest: f64,
	best: Best,
}

/// Vector3.dot.
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn length_sq(a: V3) -> f64 {
	a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}
fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `exitDistance`: the push along unit `dir` that takes `w` (relative to the blocker point) to `reach` from it.
fn exit_distance(w: V3, dir: V3, reach: f64) -> f64 {
	let along = dot(w, dir);
	let inside = length_sq(w) - reach * reach;
	-along + math::sqrt(jmax(0.0, along * along - inside))
}

impl ContactProjector {
	/// The JS defaults: allow 0, margin 0.004, passes 4, maxSteps 32.
	pub fn new(blockers: Vec<ContactCapsule>, allow: Allow, margin: f64, passes: f64, max_steps: f64) -> ContactProjector {
		// sweep spacing: no substep longer than the thinnest blocker's radius (Math.min of none is Infinity)
		let thinnest = jmax(0.005, blockers.iter().map(|b| b.radius).fold(f64::INFINITY, jmin));
		ContactProjector { blockers, allow, margin, passes, max_steps, thinnest, best: Best::default() }
	}

	/// From the JS options object (`allow` as a number only; a lookup is given through `new`).
	pub fn from_options(options: &TVal) -> ContactProjector {
		let num = |k: &str, default: f64| match options.get(k) {
			TVal::Undef => default,
			TVal::Null => 0.0,
			TVal::Num(n) => *n,
			TVal::Bool(b) => *b as i32 as f64,
			_ => f64::NAN,
		};
		let blockers = match options.get("blockers") {
			TVal::Arr(list) => list.iter().map(ContactCapsule::from_tval).collect(),
			_ => Vec::new(),
		};
		let allow = Allow::Depth(match options.get("allow") {
			TVal::Undef | TVal::Null => 0.0,
			TVal::Num(n) => *n,
			_ => f64::NAN,
		});
		ContactProjector::new(blockers, allow, num("margin", 0.004), num("passes", 4.0), num("maxSteps", 32.0))
	}

	fn allowed(&self, probe: &str, blocker: &str) -> f64 {
		match &self.allow {
			Allow::Depth(d) => jmax(0.0, *d),
			Allow::Lookup(f) => jmax(0.0, f(probe, blocker).unwrap_or(0.0)),
		}
	}

	/// `deepest`: the deepest probe / blocker pair past its allowance into `best`; false when none.
	fn deepest(&mut self, capsules: &[ContactCapsule]) -> bool {
		self.best.depth = 0.0;
		for capsule in capsules {
			for i in 0..self.blockers.len() {
				let blocker = &self.blockers[i];
				let reach = capsule.radius + blocker.radius - self.allowed(&capsule.id, &blocker.id);
				let (on_probe, on_blocker, d2) = closest_points_segment_segment(capsule.a, capsule.b, blocker.a, blocker.b);
				let dist = math::sqrt(d2);
				if reach - dist <= self.best.depth {
					continue;
				}
				self.best = Best { depth: reach - dist, reach, probe: on_probe, blocker: on_blocker };
			}
		}
		self.best.depth > 0.0
	}

	/// `firstTouch`: the sweep from the handle as displayed to the target; None when the path never got clean.
	fn first_touch(&mut self, target: V3, probe: &mut dyn FnMut(V3) -> Vec<ContactCapsule>, from_at: V3, from_capsules: &[ContactCapsule]) -> Option<(Touch, V3)> {
		let raw = math::ceil(distance(from_at, target) / self.thinnest);
		let steps = jmin(self.max_steps, jmax(1.0, raw));
		let mut was_clean = !self.deepest(from_capsules);
		let mut clean = from_at;
		let mut k = 1.0;
		while k <= steps {
			let at = if k == steps { target } else { lerp(from_at, target, k / steps) };
			let capsules = probe(at);
			if !self.deepest(&capsules) {
				was_clean = true;
				clean = at;
			} else if was_clean {
				return Some((Touch::Hit { at, clean }, clean));
			}
			k += 1.0;
		}
		if was_clean {
			Some((Touch::Clean, clean))
		} else {
			None
		}
	}

	/// `project(target, probe, lastGood, from)`: move `target` out of the blockers. `probe` answers the dragged
	/// limb's capsules with its handle at a candidate; `from` is the handle and the limb's capsules as displayed
	/// when the event began (default: `last_good`, probed there).
	pub fn project(&mut self, target: V3, probe: &mut dyn FnMut(V3) -> Vec<ContactCapsule>, last_good: Option<V3>, from: Option<(V3, Vec<ContactCapsule>)>) -> Projected {
		let mut out = target;
		let mut contact = false;
		if self.blockers.is_empty() {
			return Projected { target: out, contact, depth: 0.0 };
		}
		let hit = match last_good {
			Some(good) => {
				let (at, capsules) = match from {
					Some(f) => f,
					None => (good, probe(good)),
				};
				self.first_touch(out, probe, at, &capsules)
			}
			None => None,
		};
		let mut hit_clean = None;
		let keep = match &hit {
			Some((Touch::Clean, _)) => return Projected { target: out, contact, depth: 0.0 },
			Some((Touch::Hit { at, clean }, _)) => {
				out = *at;
				hit_clean = Some(*clean);
				Some(*clean)
			}
			None => last_good,
		};
		let mut pass = 0.0;
		while pass < self.passes {
			let capsules = probe(out);
			if !self.deepest(&capsules) {
				return Projected { target: out, contact, depth: 0.0 };
			}
			contact = true;
			let w = sub(self.best.probe, self.best.blocker);
			let mut dir = w;
			if let Some(keep) = keep {
				let side = sub(keep, self.best.blocker);
				// a normal pointing away from the side the hand came from is the far side of the body
				if length_sq(side) > EPS && (length_sq(dir) <= EPS || dot(dir, side) < 0.0) {
					dir = side;
				}
			}
			if length_sq(dir) <= EPS {
				dir = [0.0, 1.0, 0.0];
			}
			let dir = normalize(dir);
			let push = exit_distance(w, dir, self.best.reach + self.margin);
			out = [out[0] + dir[0] * push, out[1] + dir[1] * push, out[2] + dir[2] * push];
			pass += 1.0;
		}
		let capsules = probe(out);
		let left = if self.deepest(&capsules) { self.best.depth } else { 0.0 };
		// the passes did not get the probed limb out: fall back to the last clean substep of the sweep
		if left > 0.0 {
			if let Some(clean) = hit_clean {
				return Projected { target: clean, contact: true, depth: 0.0 };
			}
		}
		Projected { target: out, contact, depth: left }
	}
}

/// `createContactProjector` (motion/contact-project.js): the JS answers `{ project }`; the Rust caller builds a
/// `ContactProjector` (`ContactProjector::new` or `from_options`).
pub fn create_contact_projector(arg0: &TVal) -> TVal {
	let _projector = ContactProjector::from_options(arg0);
	TVal::Obj(vec![("project".into(), TVal::Fn("project".into()))])
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("createContactProjector", |c: &mut Call| -> Res<TVal> { Ok(create_contact_projector(c.arg(0))) }),
];

#[cfg(test)]
mod tests {
	use super::*;

	/// `project` against the JS original on the recorded drags' blockers with a probe limb and seeded targets (the
	/// lane's collide-ref.mjs writes the cases). `CC_POSE_COLLIDE_REF=<corpus/pose-collide/traces>`
	static PROJECT_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

	#[test]
	fn project_as_the_js() {
		let Some(dir) = std::env::var_os("CC_POSE_COLLIDE_REF") else { return };
		let adapters: &[(&str, trace::Adapter)] = &[("projectCases", |c: &mut Call| -> Res<TVal> {
			let opts = c.arg(0).clone();
			let blockers: Vec<ContactCapsule> = match opts.get("blockers") {
				TVal::Arr(list) => list.iter().map(ContactCapsule::from_tval).collect(),
				_ => Vec::new(),
			};
			let first_a = blockers[0].a;
			let shoulder = [first_a[0] + 0.45, first_a[1] + 0.3, first_a[2]];
			let mut probe = |at: V3| vec![
				ContactCapsule { id: "leftForeArm".into(), a: shoulder, b: at, radius: 0.045 },
				ContactCapsule { id: "leftHand".into(), a: at, b: [at[0] + -0.08, at[1] + 0.0, at[2] + 0.0], radius: 0.04 },
			];
			let TVal::Arr(cases) = c.arg(1).clone() else { return Ok(TVal::Null) };
			let mut out = Vec::new();
			for case in &cases {
				let allow = match case.get("allow") {
					TVal::Num(n) => Allow::Depth(*n),
					_ => Allow::Lookup(Box::new(|_p: &str, b: &str| if b.ends_with("torso") { Some(0.03) } else { None })),
				};
				let k = case.get("k").num();
				let (passes, steps) = if k == 7.0 { (1.0, 3.0) } else { (4.0, 32.0) };
				let lookup = !matches!(allow, Allow::Depth(_));
				let mut projector = ContactProjector::new(blockers.clone(), allow, 0.004, passes, steps);
				let last_good = trace::v3(case.get("lastGood"));
				let from = case.get("withFrom").truthy().then(|| (last_good, probe(last_good)));
				let last = case.get("useLast").truthy().then_some(last_good);
				let target = trace::v3(case.get("target"));
				let r = projector.project(target, &mut probe, last, from.clone());
				// timing against the JS on the same inputs (collide-time.mjs: x100 per case, a new projector each)
				let mut run = || {
					let allow = if lookup { Allow::Lookup(Box::new(|_p: &str, b: &str| if b.ends_with("torso") { Some(0.03) } else { None })) } else { Allow::Depth(case.get("allow").num()) };
					let from = case.get("withFrom").truthy().then(|| (last_good, probe(last_good)));
					std::hint::black_box(ContactProjector::new(blockers.clone(), allow, 0.004, passes, steps).project(target, &mut probe, last, from));
				};
				for _ in 0..10 {
					run();
				}
				let t0 = std::time::Instant::now();
				for _ in 0..100 {
					run();
				}
				PROJECT_NS.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
				out.push(TVal::Obj(vec![("target".into(), TVal::V3(r.target)), ("contact".into(), TVal::Bool(r.contact)), ("depth".into(), TVal::Num(r.depth))]));
			}
			Ok(TVal::Arr(out))
		}), ("projectEdges", project_edges)];
		let r = trace::check_module(std::path::Path::new(&dir), "motion/contact-project.js", adapters);
		println!("projectCases and projectEdges: {} of {} samples pass; project 12800 calls: {:.1} ms", r.pass, r.samples, PROJECT_NS.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e6);
		for d in r.differ.iter().take(10) {
			println!("  differ: {d}");
		}
		assert_eq!(r.pass, r.samples);
	}

	/// projectEdges: the ends of the option ranges and odd inputs (passes 0, maxSteps 1, margin 0, negative allows, a
	/// tie, a NaN radius, a capped sweep, no lastGood, a sweep start away from lastGood); the lane's project-edges.mjs
	/// writes the cases. Checked by project_as_the_js.
	fn project_edges(c: &mut Call) -> Res<TVal> {
		let blockers: Vec<ContactCapsule> = match c.arg(0) {
			TVal::Arr(list) => list.iter().map(ContactCapsule::from_tval).collect(),
			_ => Vec::new(),
		};
		let shoulder = trace::v3(c.arg(1));
		let mut probe = |at: V3| vec![
			ContactCapsule { id: "leftForeArm".into(), a: shoulder, b: at, radius: 0.045 },
			ContactCapsule { id: "leftHand".into(), a: at, b: [at[0] + -0.08, at[1] + 0.0, at[2] + 0.0], radius: 0.04 },
		];
		let TVal::Arr(cases) = c.arg(2).clone() else { return Ok(TVal::Null) };
		let mut out = Vec::new();
		for case in &cases {
			let allow = match case.get("allow") {
				TVal::Num(n) => Allow::Depth(*n),
				TVal::Str(s) if s == "neg" => Allow::Lookup(Box::new(|_p: &str, _b: &str| Some(-0.05))),
				_ => Allow::Lookup(Box::new(|_p: &str, b: &str| if b.ends_with("torso") { Some(0.03) } else { None })),
			};
			let mut projector = ContactProjector::new(blockers.clone(), allow, case.get("margin").num(), case.get("passes").num(), case.get("maxSteps").num());
			let last = match case.get("lastGood") {
				TVal::V3(v) => Some(*v),
				_ => None,
			};
			let from = match case.get("fromAt") {
				TVal::V3(v) => Some((*v, probe(*v))),
				_ => None,
			};
			let r = projector.project(trace::v3(case.get("target")), &mut probe, last, from);
			out.push(TVal::Obj(vec![("target".into(), TVal::V3(r.target)), ("contact".into(), TVal::Bool(r.contact)), ("depth".into(), TVal::Num(r.depth))]));
		}
		Ok(TVal::Arr(out))
	}

	#[test]
	fn no_blockers_leaves_the_target() {
		let mut p = ContactProjector::new(Vec::new(), Allow::Depth(0.0), 0.004, 4.0, 32.0);
		let r = p.project([1.0, 2.0, 3.0], &mut |_| Vec::new(), Some([0.0; 3]), None);
		assert_eq!(r, Projected { target: [1.0, 2.0, 3.0], contact: false, depth: 0.0 });
	}
}
