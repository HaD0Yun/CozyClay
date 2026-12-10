//! src/motion3/body.js. The body a limb must stay out of, fitted from the rig's skin (tools/motion3/extract-body.mjs): a
//! signed distance grid per skinned bone in that bone's bind frame (the bone carries it rigidly; outside positive,
//! metres) and, for the limbs, the skin radius along the bone. A limb collides as spheres on its bone axis
//! (limb_probes); body_distance is the nearest skin of every other bone but the limb's own neighbours (skip_of), so an
//! arm reads the torso, the head, the legs and the other arm.
//!
//! The shipped fits (rigs/<model>-body.json) come in through include_str! and are read the first time a body is asked
//! for; a registered rig's fit is made by its `register_body` maker on first use. The JS caches the grid centres per
//! pose state (a WeakMap); here they are computed per call (centres_at), the same doubles, so forgetCentres has no
//! counterpart.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use super::compiler::math::{add, apply, clamp, dot, len, scale, sub, V3};
use super::compiler::skeleton::{Skeleton, State};
use super::rigs::adapt_body::{fit_of, BodyFit};
use crate::math as jm;

/// Distance read outside a grid: far enough that no probe counts it as touching.
const FAR: f64 = 0.1;
const OUT_MAX: f64 = 0.25;
/// How far (m) a wrist target stays off the skin (the hand's radius at the wrist, and a little).
pub const HAND_CLEAR: f64 = 0.03;

/// One bone's grid: its bone, corner, cell counts, distances (mm, signed bytes), centre and half diagonal (bind frame).
#[derive(Clone, Debug, PartialEq)]
pub struct BodyGrid {
	pub b: usize,
	pub min: V3,
	pub dims: [usize; 3],
	pub data: Vec<i8>,
	pub centre: V3,
	pub reach: f64,
}

/// bodyFor's answer: { step, grids, radii, skip }. radii and skip are keyed by bone index in ascending order (the JS
/// object's integer keys).
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
	pub step: f64,
	pub grids: Vec<BodyGrid>,
	pub radii: BTreeMap<usize, Vec<[f64; 2]>>,
	pub skip: BTreeMap<usize, BTreeSet<usize>>,
}

/// What a wrist target keeps out of (wristBody): the body and the bones it skips.
#[derive(Clone, Debug)]
pub struct WristBody {
	pub body: Rc<Body>,
	pub skip: BTreeSet<usize>,
}

/// limbDepth's answer: { depth, p, into, r } (into -1 and p, r None when clear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimbDepth {
	pub depth: f64,
	pub p: Option<V3>,
	pub into: i64,
	pub r: Option<f64>,
}

/// The maker a registered rig gives (registerBody's `make`): it reads the shipped fits through `file_fit`.
pub type MakeFit = Rc<dyn Fn(&dyn Fn(&str) -> Rc<BodyFit>) -> BodyFit>;

thread_local! {
	static FITS: RefCell<HashMap<String, Rc<BodyFit>>> = RefCell::new(HashMap::new());
	static MADE: RefCell<HashMap<String, MakeFit>> = RefCell::new(HashMap::new());
	static CACHE: RefCell<HashMap<String, Rc<Body>>> = RefCell::new(HashMap::new());
}

/// BODIES: the shipped fit file of a model.
fn shipped_fit(model: &str) -> Option<&'static str> {
	match model {
		"y-bot-tpose" => Some(include_str!("../../../../../../src/motion3/rigs/y-bot-tpose-body.json")),
		"x-bot-tpose" => Some(include_str!("../../../../../../src/motion3/rigs/x-bot-tpose-body.json")),
		_ => None,
	}
}

/// fileFit(model): the shipped fit of a model, read once.
pub fn file_fit(model: &str) -> Rc<BodyFit> {
	if let Some(f) = FITS.with(|m| m.borrow().get(model).cloned()) {
		return f;
	}
	let text = shipped_fit(model).unwrap_or_else(|| panic!("motion body fit {model}: no such fit"));
	let value = cc_doc::json::parse(text).unwrap_or_else(|e| panic!("motion body fit {model}: {e:?}"));
	let fit = Rc::new(fit_of(&value));
	FITS.with(|m| m.borrow_mut().insert(model.to_string(), fit.clone()));
	fit
}

/// registerBody(sk, make): gives skeleton sk's model the fit make(fileFit) returns, made on first use. Keyed by the
/// model name (the JS keys by the skeleton object): registering a model again replaces its fit for every later read.
pub fn register_body(sk: &Skeleton, make: MakeFit) {
	MADE.with(|m| m.borrow_mut().insert(sk.model.clone(), make));
	CACHE.with(|c| c.borrow_mut().remove(&sk.model));
}

fn fit_for(sk: &Skeleton) -> BodyFit {
	match MADE.with(|m| m.borrow().get(&sk.model).cloned()) {
		Some(make) => make(&|model: &str| file_fit(model)),
		None => (*file_fit(&sk.model)).clone(),
	}
}

/// skipOf: the neighbours a limb bone may touch without colliding: itself, its parent, its children, and for an upper
/// arm the collarbone and chest it hangs from (only near the shoulder: see limb_probes), for a thigh the spine.
fn skip_of(sk: &Skeleton, b: usize) -> BTreeSet<usize> {
	let mut out = BTreeSet::new();
	out.insert(b);
	let parent = sk.parent[b];
	if parent >= 0 {
		out.insert(parent as usize);
	}
	out.extend(sk.children[b].iter().copied());
	let name = sk.names[b].as_str();
	if (name == "LeftArm" || name == "RightArm") && parent >= 0 && sk.parent[parent as usize] >= 0 {
		out.insert(sk.parent[parent as usize] as usize);
	}
	if name == "LeftUpLeg" || name == "RightUpLeg" {
		if let Some(spine) = sk.idx("Spine") {
			out.insert(spine);
		}
	}
	out
}

/// The body of skeleton sk made from fit `fit` (bodyFor's construction).
pub fn body_from_fit(sk: &Skeleton, fit: &BodyFit) -> Body {
	let step = fit.step;
	let grids = fit
		.grids
		.iter()
		.filter_map(|(name, g)| {
			let b = sk.idx(name)?;
			let half = [0, 1, 2].map(|k| ((g.dims[k] as f64 - 1.0) * step) / 2.0);
			let centre = [0, 1, 2].map(|k| g.min[k] + half[k]);
			Some(BodyGrid { b, min: g.min, dims: g.dims, data: g.data.clone(), centre, reach: len(half) })
		})
		.collect();
	let radii: BTreeMap<usize, Vec<[f64; 2]>> = fit.radii.iter().filter_map(|(name, r)| Some((sk.idx(name)?, r.clone()))).collect();
	let skip = radii.keys().map(|&b| (b, skip_of(sk, b))).collect();
	Body { step, grids, radii, skip }
}

/// bodyFor(sk): the fitted body of skeleton sk, or None for a rig without one.
pub fn body_for(sk: &Skeleton) -> Option<Rc<Body>> {
	let made = MADE.with(|m| m.borrow().contains_key(&sk.model));
	if shipped_fit(&sk.model).is_none() && !made {
		return None;
	}
	if let Some(b) = CACHE.with(|c| c.borrow().get(&sk.model).cloned()) {
		return Some(b);
	}
	let body = Rc::new(body_from_fit(sk, &fit_for(sk)));
	CACHE.with(|c| c.borrow_mut().insert(sk.model.clone(), body.clone()));
	Some(body)
}

/// Trilinear signed distance (m) of a point in grid g's bone frame.
fn sample(body: &Body, g: &BodyGrid, q: V3) -> f64 {
	let [nx, ny, nz] = g.dims;
	let step = body.step;
	let fx = (q[0] - g.min[0]) / step;
	let fy = (q[1] - g.min[1]) / step;
	let fz = (q[2] - g.min[2]) / step;
	if fx < 0.0 || fy < 0.0 || fz < 0.0 || fx > nx as f64 - 1.0 || fy > ny as f64 - 1.0 || fz > nz as f64 - 1.0 || fx.is_nan() || fy.is_nan() || fz.is_nan() {
		// a NaN fails every comparison in the JS and reads the grid at NaN, which answers NaN
		if fx.is_nan() || fy.is_nan() || fz.is_nan() {
			return f64::NAN;
		}
		return FAR;
	}
	let x = jm::min(nx as f64 - 2.0, jm::floor(fx));
	let y = jm::min(ny as f64 - 2.0, jm::floor(fy));
	let z = jm::min(nz as f64 - 2.0, jm::floor(fz));
	let (u, v, w) = (fx - x, fy - y, fz - z);
	let (x, y, z) = (x as usize, y as usize, z as usize);
	let at = |i: usize, j: usize, k: usize| g.data.get(((x + i) * ny + y + j) * nz + z + k).map(|&d| d as f64).unwrap_or(f64::NAN);
	let c00 = at(0, 0, 0) * (1.0 - u) + at(1, 0, 0) * u;
	let c01 = at(0, 0, 1) * (1.0 - u) + at(1, 0, 1) * u;
	let c10 = at(0, 1, 0) * (1.0 - u) + at(1, 1, 0) * u;
	let c11 = at(0, 1, 1) * (1.0 - u) + at(1, 1, 1) * u;
	((c00 * (1.0 - v) + c10 * v) * (1.0 - w) + (c01 * (1.0 - v) + c11 * v) * w) / 1000.0
}

/// centresAt: each grid's centre in the world at state s.
pub fn centres_at(body: &Body, s: &State) -> Vec<V3> {
	body.grids.iter().map(|g| add(s.p[g.b], apply(&s.r[g.b], g.centre))).collect()
}

/// bodyDistance(body, s, p, skip): signed distance (m) from p to the skin of every bone not in `skip`, with the bone it
/// came from (-1: none within FAR).
pub fn body_distance(body: &Body, s: &State, p: V3, skip: Option<&BTreeSet<usize>>) -> (f64, i64) {
	let mut best = FAR;
	let mut bone = -1i64;
	let c = centres_at(body, s);
	for (i, g) in body.grids.iter().enumerate() {
		let q = c[i];
		if skip.is_some_and(|k| k.contains(&g.b)) || jm::hypot3(p[0] - q[0], p[1] - q[1], p[2] - q[2]) - g.reach > best {
			continue;
		}
		let r = &s.r[g.b];
		let o = s.p[g.b];
		let (v0, v1, v2) = (p[0] - o[0], p[1] - o[1], p[2] - o[2]);
		let d = sample(body, g, [r[0][0] * v0 + r[1][0] * v1 + r[2][0] * v2, r[0][1] * v0 + r[1][1] * v1 + r[2][1] * v2, r[0][2] * v0 + r[1][2] * v1 + r[2][2] * v2]);
		if d < best {
			best = d;
			bone = g.b as i64;
		}
	}
	(best, bone)
}

/// bodyNormal(body, s, p, skip, h = 0.01): unit direction out of the skin at p (central differences of body_distance).
pub fn body_normal(body: &Body, s: &State, p: V3, skip: Option<&BTreeSet<usize>>, h: f64) -> Option<V3> {
	let g = [0, 1, 2].map(|k| {
		let mut e = [0.0; 3];
		e[k] = h;
		body_distance(body, s, add(p, e), skip).0 - body_distance(body, s, sub(p, e), skip).0
	});
	let l = len(g);
	if l > 1e-9 {
		Some(scale(g, 1.0 / l))
	} else {
		None
	}
}

/// rootOf: the share of an upper arm (its armpit half) or a thigh near the trunk that is left out of its probes.
fn root_of(name: &str) -> f64 {
	match name {
		"LeftArm" | "RightArm" => 0.5,
		"LeftUpLeg" | "RightUpLeg" => 0.3,
		_ => 0.0,
	}
}

/// axisEnd(sk, b): where limb bone b's axis ends: its child joint, for a hand the middle finger's knuckle (the first child
/// is a thumb or a ring finger, rig by rig).
pub fn axis_end(sk: &Skeleton, b: usize) -> Option<usize> {
	let name = &sk.names[b];
	match name.strip_suffix("Hand") {
		Some(stem) => sk.idx(&format!("{stem}HandMiddle1")),
		None => sk.children[b].first().copied(),
	}
}

/// A probe on a limb's axis: { p, r, t }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
	pub p: V3,
	pub r: f64,
	pub t: f64,
}

/// limbProbes: spheres on limb bone b's axis (to axis_end), from the fitted skin radius, past root_of.
fn limb_probes(body: &Body, sk: &Skeleton, s: &State, b: usize) -> Vec<Probe> {
	let (Some(prof), Some(child)) = (body.radii.get(&b), axis_end(sk, b)) else { return Vec::new() };
	let a = s.p[b];
	let axis = sub(s.p[child], a);
	let root = root_of(&sk.names[b]);
	prof.iter().filter(|tr| tr[0] >= root).map(|&[t, r]| Probe { p: add(a, scale(axis, t)), r, t }).collect()
}

/// TRUNK: /^(Spine\d?|Neck|Head)$/
fn trunk(n: &str) -> bool {
	matches!(n, "Neck" | "Head" | "Spine") || n.strip_prefix("Spine").is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit())
}

/// axisOf: a trunk bone's axis goes to its trunk child, a limb's to axis_end.
fn axis_of(sk: &Skeleton, b: usize) -> Option<usize> {
	sk.children[b].iter().copied().find(|&j| trunk(&sk.names[j])).or_else(|| axis_end(sk, b))
}

/// keepOut(body, sk, s, p, clear, skip): point p moved out of the body (bones not in `skip`) until its skin distance is
/// at least `clear`, along the line from the axis of the bone it is in (found by bisection). None where p stays (the
/// JS answers p itself).
pub fn keep_out(body: &Body, sk: &Skeleton, s: &State, p: V3, clear: f64, skip: Option<&BTreeSet<usize>>) -> Option<V3> {
	let (d, hit) = body_distance(body, s, p, skip);
	if d >= clear || hit < 0 {
		return None;
	}
	let hit = hit as usize;
	let a = s.p[hit];
	let bp = axis_of(sk, hit).map(|e| s.p[e]).unwrap_or(a);
	let ab = sub(bp, a);
	let t = if dot(ab, ab) > 1e-9 { clamp(dot(sub(p, a), ab) / dot(ab, ab), 0.0, 1.0) } else { 0.0 };
	let off = sub(p, add(a, scale(ab, t)));
	let dir = if len(off) > 1e-4 { Some(scale(off, 1.0 / len(off))) } else { body_normal(body, s, p, skip, 0.01) };
	let dir = dir?;
	// clear of the bone it is in (another bone on the way out is the next call's: one bone at a time stays bounded)
	let only: BTreeSet<usize> = body.grids.iter().map(|g| g.b).filter(|&b| b != hit).collect();
	let clear_at = |k: f64| body_distance(body, s, add(p, scale(dir, k)), Some(&only)).0 >= clear;
	let (mut lo, mut hi) = (0.0, 0.02);
	while !clear_at(hi) && hi < OUT_MAX {
		lo = hi;
		hi = jm::min(OUT_MAX, hi * 2.0);
	}
	for _ in 0..10 {
		let mid = (lo + hi) / 2.0;
		if clear_at(mid) {
			hi = mid;
		} else {
			lo = mid;
		}
	}
	Some(add(p, scale(dir, hi)))
}

/// /(Arm|ForeArm|Hand|Neck|Head.*)$/: the bones a wrist target does not keep out of.
fn wrist_skips(name: &str) -> bool {
	name.ends_with("Arm") || name.ends_with("Hand") || name.ends_with("Neck") || name.contains("Head")
}

/// wristBody(sk): what a wrist target keeps out of: the body but the arms (they move with it) and the head and neck (a
/// hand comes to the mouth or the face on purpose). None without a body.
pub fn wrist_body(sk: &Skeleton) -> Option<WristBody> {
	let body = body_for(sk)?;
	let skip = sk.names.iter().enumerate().filter(|(_, n)| wrist_skips(n)).map(|(b, _)| b).collect();
	Some(WristBody { body, skip })
}

/// segmentDepth(body, sk, s, b, A, B): how deep (m) limb bone b goes into the rest of the body were its axis A-B, 0 when
/// clear.
pub fn segment_depth(body: &Body, sk: &Skeleton, s: &State, b: usize, a: V3, bp: V3) -> f64 {
	let mut worst = 0.0;
	let root = root_of(&sk.names[b]);
	for &[t, r] in body.radii.get(&b).map(|v| v.as_slice()).unwrap_or(&[]) {
		if t < root {
			continue;
		}
		let (d, bone) = body_distance(body, s, add(a, scale(sub(bp, a), t)), body.skip.get(&b));
		if bone >= 0 {
			worst = jm::max(worst, r - d);
		}
	}
	worst
}

/// limbDepth(body, sk, s, b): how far (m) limb bone b's skin goes into the rest of the body at state s (0 when clear),
/// where, and into which bone.
pub fn limb_depth(body: &Body, sk: &Skeleton, s: &State, b: usize) -> LimbDepth {
	let mut worst = LimbDepth { depth: 0.0, p: None, into: -1, r: None };
	for probe in limb_probes(body, sk, s, b) {
		let (d, bone) = body_distance(body, s, probe.p, body.skip.get(&b));
		let depth = probe.r - d;
		if bone >= 0 && depth > worst.depth {
			worst = LimbDepth { depth, p: Some(probe.p), into: bone, r: Some(probe.r) };
		}
	}
	worst
}

#[cfg(test)]
mod tests {
	use super::super::compiler::skeleton::{rest_state, x_bot};
	use super::*;

	#[test]
	fn rest_body_reads_the_skin() {
		let sk = x_bot();
		let body = body_for(sk).expect("the X Bot has a fit");
		assert!(!body.grids.is_empty());
		let s = rest_state(sk);
		// the chest's centre is inside the body, a point a metre in front is outside every grid
		let chest = s.p[sk.i("Spine2")];
		let (d, bone) = body_distance(&body, &s, chest, None);
		assert!(d < 0.0 && bone >= 0, "{d} {bone}");
		let (far, none) = body_distance(&body, &s, add(chest, [0.0, 0.0, 1.0]), None);
		assert_eq!((far, none), (FAR, -1));
		// out of the chest the normal points forward-ish from inside: a point just in front of the chest
		let front = add(chest, [0.0, 0.0, 0.08]);
		let n = body_normal(&body, &s, front, None, 0.01);
		assert!(n.is_some());
		assert!((len(n.unwrap()) - 1.0).abs() < 1e-9);
	}

	#[test]
	fn keep_out_moves_a_point_to_the_skin() {
		let sk = x_bot();
		let body = body_for(sk).unwrap();
		let s = rest_state(sk);
		let chest = s.p[sk.i("Spine2")];
		let p = add(chest, [0.0, 0.0, 0.02]);
		let out = keep_out(&body, sk, &s, p, HAND_CLEAR, None).expect("inside: moved");
		let hit = body_distance(&body, &s, p, None).1 as usize;
		let only: BTreeSet<usize> = body.grids.iter().map(|g| g.b).filter(|&b| b != hit).collect();
		assert!(body_distance(&body, &s, out, Some(&only)).0 >= HAND_CLEAR);
		// a clear point stays
		assert_eq!(keep_out(&body, sk, &s, add(chest, [0.0, 0.0, 1.0]), HAND_CLEAR, None), None);
	}

	/// The JS body.js's answers on the X Bot at rest (run once in Node).
	#[test]
	fn as_the_js() {
		let sk = x_bot();
		let body = body_for(sk).unwrap();
		let s = rest_state(sk);
		let chest = s.p[sk.i("Spine2")];
		assert_eq!(body_distance(&body, &s, chest, None), (-0.10667773866666666, 3));
		assert_eq!(body_distance(&body, &s, [chest[0] + 0.03, chest[1] - 0.1, chest[2] + 0.11], None), (-0.010578500660654811, 1));
		assert_eq!(keep_out(&body, sk, &s, add(chest, [0.0, 0.0, 0.02]), HAND_CLEAR, None), Some([1.8291488873430704e-8, 1.3357119939581565, 0.014792582790934266]));
		let a = sk.i("LeftArm");
		assert_eq!(segment_depth(&body, sk, &s, a, s.p[a], s.p[sk.i("RightArm")]), 0.11558549915179817);
		assert_eq!(limb_depth(&body, sk, &s, sk.i("LeftUpLeg")), LimbDepth { depth: 0.0, p: None, into: -1, r: None });
	}

	#[test]
	fn rest_arms_hang_clear() {
		let sk = x_bot();
		let body = body_for(sk).unwrap();
		let s = rest_state(sk);
		// the bind T-pose: the forearm is out to the side, clear of the trunk
		let fa = sk.i("LeftForeArm");
		let d = limb_depth(&body, sk, &s, fa);
		assert_eq!(d.into, -1);
		assert_eq!(d.depth, 0.0);
		let a = sk.i("LeftArm");
		assert_eq!(segment_depth(&body, sk, &s, fa, s.p[fa], s.p[sk.i("LeftHand")]), 0.0);
		// the upper arm swung through the chest goes into it
		let into = segment_depth(&body, sk, &s, a, s.p[a], s.p[sk.i("RightArm")]);
		assert!(into > 0.0, "{into}");
		let wb = wrist_body(sk).unwrap();
		assert!(wb.skip.contains(&sk.i("Head")) && wb.skip.contains(&sk.i("LeftForeArm")) && !wb.skip.contains(&sk.i("Spine2")));
		assert_eq!(axis_end(sk, sk.i("LeftHand")), sk.idx("LeftHandMiddle1"));
	}
}
