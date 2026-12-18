//! qa/grasp-checks.js: does the hand hold what it carries (#816)? On the physical-grasp path: a carry with no at/along
//! or naming a carry grasp, on grab..release, and a fit on an object anchor with grasp while it holds (its weight and
//! its fingers' grip at least HELD). With fix.grasp false the carries it would seat are judged as they are held; fix:
//! false judges none. The fingers are phalanx capsules (PHALANX m) against the held object's shapes (shapes.js):
//!   FINGER_PEN  "<Bone> into <id>": a phalanx's skin deeper than PEN in it
//!   THUMB_OFF   "<side> thumb off <id>": a power or spherical hold whose fingers grip it with the thumb tip farther than GAP
//!   FINGER_GAP  "<side> fingers off <id>": fewer than 3 of the 4 fingertips within GAP of its surface (pinch: the thumb
//!               and the index); the thumb and two fingers hold too (a tripod)
//!   PALM_OFF    "<side> palm off <id>": a palm or support hold whose palm (the PALM capsule) is farther than GAP from it
//!   PALM_GAP    "<side> palm centre off <id>": a hand fitted to an object anchor on a bar (a part BAR_LONG or longer and
//!               under BAR_THICK across), with any grasp or none (a plain fit whose effector is on the hand, within
//!               HAND_FIT of its palm centre), whose palm centre is farther than PALM_REACH from the bar's surface
//!   TIPS_OFF    "<side> fingertips not under <id>": a support hold with fewer than 3 of the 4 fingertips under its box's
//!               bottom face, on a frame whose box stands SUPPORT_SLIDE clear of what is under it on every frame within
//!               SUPPORT_LEAD of it (../sockets.js). value: the tips not under, limit 1
//!   SUPPORT     "<id> not supported": nothing touching it from below holds its centre over its contacts (within
//!               SUPPORT_TOL across), no thumb presses against the fingers (OPPOSE deg between their contact normals)
//!               and the contacts do not enclose it (their normals no more than ENCLOSE deg apart)
use super::com::by_xz;
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

const PHALANX: f64 = 0.009;
const PALM: f64 = 0.022;
const PEN: f64 = 0.004;
const GAP: f64 = 0.008;
const HELD: f64 = 0.995;
const SUPPORT_TOL: f64 = 0.01;
const OPPOSE: f64 = 120.0;
const ENCLOSE: f64 = 150.0;
const BELOW: f64 = -0.3;
const ARRIVED: f64 = 0.03;
const TIP_BELOW: f64 = 0.025;
const TIP_IN: f64 = 0.006;
/// How far (m) a power grip's palm centre may be from the bar it grips; a bar is a part at least BAR_LONG along and
/// under BAR_THICK across.
const PALM_REACH: f64 = 0.04;
const BAR_LONG: f64 = 0.15;
const BAR_THICK: f64 = 0.045;
/// A fit with no grasp is a hand on its anchor when its effector is this near (m) the palm centre.
const HAND_FIT: f64 = 0.1;
const FINGERS: [&str; 4] = ["Index", "Middle", "Ring", "Pinky"];

fn side_of(k: &str) -> &'static str {
	if k == "l" {
		"Left"
	} else {
		"Right"
	}
}

/// The grasp a held object takes when the spec names none: a sphere's hand cups it, a cylinder's wraps it.
fn default_grasp(out: &dyn Out, scene: &Value, id: &str) -> Option<String> {
	let parts = out.parts_of(scene, id);
	let kind = if parts.len() == 1 { out.shape_kind(get(get(scene, "objects"), &parts[0])) } else { "box".into() };
	match kind.as_str() {
		"sphere" => Some("spherical".into()),
		"cylinder" => Some("power".into()),
		_ => None,
	}
}

/// A held carry or grasp fit: { id, k (hand), grasp, from, to } in absolute frames, with what a fit weighs in.
#[derive(Clone, Debug)]
pub struct HeldSpan {
	pub id: String,
	pub k: String,
	pub grasp: Option<String>,
	pub from: f64,
	pub to: f64,
	/// A fit: the fit and its anchor (held reads its weight and grip); None for a carry.
	pub fit: Option<(Value, Value)>,
	pub rests: bool,
	pub palm_only: bool,
}

impl HeldSpan {
	/// h.held(f): true for a carry; for a fit, its weight on and its grip closed (or, a plain fit, its effector on the hand).
	pub fn held(&self, out: &dyn Out, f: i64) -> bool {
		let Some((fit, a)) = &self.fit else { return true };
		let anchor = vstr_(get(fit, "anchor"));
		let side = vstr_(get(fit, "side"));
		let ch = format!("w_{anchor}_{side}");
		let on = num(baked_at(out.baked(&ch), f).unwrap_or(&NULL)).unwrap_or(0.0) >= HELD;
		if !on {
			return false;
		}
		if truthy(get(a, "grasp")) {
			let fingers = baked_at(out.baked(&format!("fingers_{side}")), f).unwrap_or(&NULL);
			let grip = entries(fingers).iter().fold(0.0, |acc, (p, v)| {
				acc + if p == "relaxed" {
					0.0
				} else {
					num(v).filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(0.0)
				}
			});
			grip >= HELD
		} else {
			on_hand(out, fit, f)
		}
	}
}

/// out.baked[ch]?.[f].
fn baked_at(v: Option<&[Value]>, f: i64) -> Option<&Value> {
	usize::try_from(f).ok().and_then(|i| v.and_then(|v| v.get(i)))
}

fn vstr_(v: &Value) -> String {
	super::goals::vstr(v)
}

/// The held carries and grasp fits.
pub fn held_spans(out: &dyn Out) -> Vec<HeldSpan> {
	let asked = out.spec();
	let scene = out.scene();
	let mut spans = Vec::new();
	let spec = if matches!(get(get(asked, "fix"), "grasp"), Value::Bool(false)) {
		let mut fix = get(asked, "fix").clone();
		fix.set("grasp", Value::Bool(true));
		let mut sp = asked.clone();
		sp.set("fix", fix);
		sp
	} else {
		asked.clone()
	};
	for (id, o) in entries(get(&spec, "objects")) {
		// the carries grasp physics seats (with fix.grasp false: the ones it would)
		if !out.is_carried(o) || !out.seats_in_hand(&spec, o, id) {
			continue;
		}
		let k = get(get(get(&spec, "props"), &vstr_(get(o, "prop"))), "hand");
		let (from, to) = out.span_of(o);
		// judged once the object has settled into the hand (seat.js): the grab itself is the transition
		if truthy(k) {
			let grasp = match get(o, "grasp") {
				Value::Null => default_grasp(out, scene, id),
				g => Some(vstr_(g)),
			};
			spans.push(HeldSpan { id: id.clone(), k: vstr_(k), grasp, from: from + SETTLE + 1.0, to, fit: None, rests: false, palm_only: false });
		}
	}
	let f0 = out.f0() as f64;
	for fit in arr(get(&spec, "fits")) {
		let anchor = vstr_(get(fit, "anchor"));
		let a = get(get(&spec, "anchors"), &anchor);
		// a rim socket (a steering wheel) keeps its rim grip: the fingers do not close on the disc the scene draws
		if s(get(a, "kind")) != Some("object") || out.socket_rim(&anchor) {
			continue;
		}
		let grasp = match get(a, "grasp") {
			Value::Null => None,
			g => Some(vstr_(g)),
		};
		spans.push(HeldSpan {
			id: vstr_(get(a, "object")),
			k: vstr_(get(fit, "side")),
			palm_only: !truthy(get(a, "grasp")),
			grasp,
			from: f0,
			to: f0 + out.frames().len() as f64 - 1.0,
			fit: Some((fit.clone(), a.clone())),
			rests: true,
		});
	}
	spans
}

/// Whether fit `fit`'s effector is on its hand at absolute frame f: within HAND_FIT of the palm centre.
fn on_hand(out: &dyn Out, fit: &Value, f: i64) -> bool {
	let Some(fr) = usize::try_from(f - out.f0()).ok().and_then(|i| out.frames().get(i)) else { return false };
	let sk = out.sk();
	let e = get(fit, "effector");
	let pj = |j: &str| sk.i(j).and_then(|i| fr.s.p.get(i).copied());
	let side = side_of(s(get(fit, "side")).unwrap_or(""));
	let (Some(h), Some(m1)) = (pj(&format!("{side}Hand")), pj(&format!("{side}HandMiddle1"))) else { return false };
	let palm = scale(add(h, m1), 0.5);
	let joints: Vec<V3> = arr(get(e, "joints")).iter().filter_map(|j| s(j).and_then(pj)).collect();
	let at_: Option<V3> = if e.get("prop").is_some() {
		v3(get(get(get(&fr.diag, "props"), &vstr_(get(e, "prop"))), &vstr_(get(e, "point"))))
	} else if !joints.is_empty() {
		Some(scale(joints.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / joints.len() as f64))
	} else {
		None
	};
	at_.is_some_and(|p| jm::hypot(&sub(p, palm)) <= HAND_FIT)
}

/// entriesAt(out, id, f): each part of `id` as { ...scene object, ...its pose at f }.
pub fn entries_at(out: &dyn Out, id: &str, f: i64) -> Vec<Value> {
	let scene = out.scene();
	out.parts_of(scene, id).iter().map(|p| spread(get(get(scene, "objects"), p), &out.object_pose_at(p, f))).collect()
}

fn is_bar(e: &Value) -> bool {
	let mut h: Vec<f64> = arr(get(e, "half")).iter().map(|v| num(v).unwrap_or(f64::NAN)).collect();
	h.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	h.len() == 3 && h[1] < BAR_THICK && 2.0 * h[2] >= BAR_LONG
}

/// The palm centre of hand k from the nearest bar of `entries` at state s, m (0 inside); None without a bar.
fn palm_gap(out: &dyn Out, sk: &Skeleton, s: &Pose, k: &str, entries: &[Value]) -> Option<f64> {
	let bars: Vec<&Value> = entries.iter().filter(|e| is_bar(e)).collect();
	if bars.is_empty() {
		return None;
	}
	let side = side_of(k);
	let c = scale(add(s.p[sk.ix(&format!("{side}Hand"))], s.p[sk.ix(&format!("{side}HandMiddle1"))]), 0.5);
	Some(jm::max(0.0, jm::min_of(&bars.iter().map(|e| out.signed_distance(e, c)).collect::<Vec<_>>())))
}

/// PALM_GAP's measure at absolute frame f: hand k's palm centre from held object `id`'s bar (m), or None outside the
/// compile or without a bar.
pub fn palm_gap_at(out: &dyn Out, k: &str, id: &str, f: i64) -> Option<f64> {
	let fr = usize::try_from(f - out.f0()).ok().and_then(|i| out.frames().get(i))?;
	palm_gap(out, out.sk(), &fr.s, k, &entries_at(out, id, f))
}

/// A palm or phalanx capsule of a hand.
#[derive(Clone, Debug)]
struct Cap {
	bone: String,
	finger: String,
	tip: bool,
	a: V3,
	b: V3,
	r: f64,
}

/// Hand k's palm and phalanx capsules on pose s; the radii scale with the rig's hand (rigScale "hand").
fn hand_capsules(sk: &Skeleton, s: &Pose, k: &str) -> Vec<Cap> {
	let side = side_of(k);
	let p = |j: String| s.p[sk.ix(&format!("{side}Hand{j}"))];
	let h = rig_scale(sk, "hand");
	let mut out = vec![Cap { bone: format!("{side}Hand"), finger: "palm".into(), tip: false, a: s.p[sk.ix(&format!("{side}Hand"))], b: p("Middle1".into()), r: PALM * h }];
	for f in FINGERS.iter().chain(["Thumb"].iter()) {
		for i in 1..=3 {
			out.push(Cap { bone: format!("{side}Hand{f}{i}"), finger: f.to_string(), tip: i == 3, a: p(format!("{f}{i}")), b: p(format!("{f}{}", i + 1)), r: PHALANX * h });
		}
	}
	out
}

/// A capsule against the held entries: its deepest depth, the closest point and the normal there.
#[derive(Clone, Debug)]
struct Touch {
	cap: Cap,
	depth: f64,
	at: Option<V3>,
	normal: Option<V3>,
}

fn contacts(out: &dyn Out, capsules: Vec<Cap>, entries: &[Value]) -> Vec<Touch> {
	capsules
		.into_iter()
		.map(|c| {
			let mut best: (f64, Option<&Value>) = (f64::NEG_INFINITY, None);
			for e in entries {
				let d = out.capsule_depth(e, c.a, c.b, c.r);
				if d > best.0 {
					best = (d, Some(e));
				}
			}
			let mid = scale(add(c.a, c.b), 0.5);
			let at_ = best.1.map(|e| out.closest_point(e, mid));
			let normal = best.1.map(|e| out.normal_at(e, mid));
			Touch { cap: c, depth: best.0, at: at_, normal }
		})
		.collect()
}

fn hull_distance(p: V3, pts: &[V3]) -> f64 {
	if pts.is_empty() {
		return f64::INFINITY;
	}
	let q = [p[0], p[2]];
	let xs: Vec<[f64; 2]> = pts.iter().map(|v| [v[0], v[2]]).collect();
	let seg = |a: [f64; 2], b: [f64; 2]| {
		let ab = [b[0] - a[0], b[1] - a[1]];
		let l2 = ab[0] * ab[0] + ab[1] * ab[1];
		let l2 = if l2 == 0.0 || l2.is_nan() { 1.0 } else { l2 };
		let t = jm::max(0.0, jm::min(1.0, ((q[0] - a[0]) * ab[0] + (q[1] - a[1]) * ab[1]) / l2));
		jm::hypot2(q[0] - a[0] - t * ab[0], q[1] - a[1] - t * ab[1])
	};
	let hull = monotone_hull(&xs);
	let n = hull.len();
	if n >= 3 && hull.iter().enumerate().all(|(i, a)| {
		let b = hull[(i + 1) % n];
		(b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) >= 0.0
	}) {
		return 0.0;
	}
	jm::min_of(&hull.iter().enumerate().map(|(i, a)| seg(*a, hull[(i + 1) % n])).collect::<Vec<_>>())
}

fn monotone_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
	let mut p = points.to_vec();
	p.sort_by(by_xz);
	let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
	if p.len() < 3 {
		return p;
	}
	let (mut lower, mut upper): (Vec<[f64; 2]>, Vec<[f64; 2]>) = (Vec::new(), Vec::new());
	for v in &p {
		while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *v) <= 0.0 {
			lower.pop();
		}
		lower.push(*v);
	}
	for v in p.iter().rev() {
		while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *v) <= 0.0 {
			upper.pop();
		}
		upper.push(*v);
	}
	lower.pop();
	upper.pop();
	lower.extend(upper);
	lower
}

/// How far held object `id` stands above what is under it at absolute frame f, as the compiler measures it for a
/// support hold (../sockets.js gapUnder): the gap (m, >= 0).
pub fn clearance_at(out: &dyn Out, id: &str, f: i64, entries: Option<&[Value]>) -> f64 {
	let scene = out.scene();
	let own;
	let entries = match entries {
		Some(e) => e,
		None => {
			own = entries_at(out, id, f);
			&own
		}
	};
	let mut ids = vec![id.to_string()];
	for p in out.parts_of(scene, id) {
		if !ids.contains(&p) {
			ids.push(p);
		}
	}
	let points: Vec<V3> = entries.iter().flat_map(|e| out.bottom_points(e, v3(get(e, "half")).unwrap_or([f64::NAN; 3]))).collect();
	out.gap_under(&ids, &points, f)
}

/// True when p is under the bottom face of one of `entries`: from TIP_BELOW under it to TIP_IN into it, inside its footprint.
fn tip_under(p: V3, entries: &[Value]) -> bool {
	entries.iter().any(|ev| {
		let e = ObjBox::of(ev);
		let h = e.h();
		let q = apply(&t(&e.r), sub(p, e.pos));
		q[1] > -TIP_BELOW && q[1] < TIP_IN && q[0].abs() < h[0] && q[2].abs() < h[2]
	})
}

fn deg_between(a: V3, b: V3) -> f64 {
	(jm::acos(jm::max(-1.0, jm::min(1.0, dot(a, b)))) * 180.0) / jm::PI
}

#[allow(clippy::too_many_arguments)]
fn frame_issues(out: &dyn Out, sk: &Skeleton, s: &Pose, h: &HeldSpan, entries: &[Value], push: &mut Push, f: i64, clear: &mut dyn FnMut() -> bool) {
	// a hand fitted to a bar holds it across the palm, whatever its grasp
	let side = side_of(&h.k).to_lowercase();
	let gap = if h.rests { palm_gap(out, sk, s, &h.k, entries) } else { None };
	if let Some(gap) = gap.filter(|g| *g > PALM_REACH) {
		push("PALM_GAP", format!("{side} palm centre off {}", h.id), f, gap, PALM_REACH);
	}
	if h.palm_only {
		return;
	}
	let touch = contacts(out, hand_capsules(sk, s, &h.k), entries);
	let grasp = h.grasp.as_deref().unwrap_or("");
	if PALM_GRASPS.contains(&grasp) && h.grasp.is_some() && touch[0].depth < -GAP {
		push("PALM_OFF", format!("{side} palm off {}", h.id), f, -touch[0].depth, GAP);
	}
	// a reach whose hand never got there is REACH's and CONTACT's to report, not the fingers'
	if h.rests && touch[0].depth < -ARRIVED {
		return;
	}
	for c in &touch {
		if c.cap.finger != "palm" && c.depth > PEN {
			push("FINGER_PEN", format!("{} into {}", c.cap.bone, h.id), f, c.depth, PEN);
		}
	}
	let tip_on = |finger: &str| touch.iter().any(|c| c.cap.finger == finger && c.cap.tip && c.depth >= -GAP);
	let fingers_on = FINGERS.iter().filter(|x| tip_on(x)).count();
	let thumb = tip_on("Thumb");
	// a pinch holds between the thumb and the index; a small ball in a tripod (the thumb and two fingers); else three fingers
	let gripped = if grasp == "pinch" { thumb && tip_on("Index") } else { fingers_on >= 3 || (thumb && fingers_on >= 2) };
	if !gripped {
		push("FINGER_GAP", format!("{side} fingers off {}", h.id), f, (fingers_on + usize::from(thumb)) as f64, if grasp == "pinch" { 2.0 } else { 3.0 });
	} else if !thumb && (grasp == "power" || grasp == "spherical") {
		let worst = jm::max_of(&touch.iter().filter(|c| c.cap.finger == "Thumb" && c.cap.tip).map(|c| c.depth).collect::<Vec<_>>());
		push("THUMB_OFF", format!("{side} thumb off {}", h.id), f, -worst, GAP);
	}
	// a support hold carries the box on its fingertips once there is room under it
	if grasp == "support" && clear() {
		let tips: Vec<Option<usize>> = FINGERS.iter().map(|x| sk.i(&format!("{}Hand{x}4", side_of(&h.k)))).collect();
		let n = tips.iter().filter(|j| j.is_some_and(|j| tip_under(s.p[j], entries))).count();
		if tips.iter().all(|j| j.is_some()) && n < 3 {
			push("TIPS_OFF", format!("{side} fingertips not under {}", h.id), f, (4 - n) as f64, 1.0);
		}
	}
	let on: Vec<&Touch> = touch.iter().filter(|c| c.depth >= -GAP && c.normal.is_some()).collect();
	let centre = |ev: &Value| {
		let e = ObjBox::of(ev);
		add(e.pos, apply(&e.r, [0.0, e.h()[1], 0.0]))
	};
	let c0 = scale(entries.iter().fold([0.0; 3], |acc, e| add(acc, centre(e))), 1.0 / entries.len() as f64);
	let normal = |c: &Touch| c.normal.unwrap_or([f64::NAN; 3]);
	let under: Vec<V3> = on.iter().filter(|c| normal(c)[1] <= BELOW).map(|c| c.at.unwrap_or([f64::NAN; 3])).collect();
	let thumb_n: Vec<V3> = on.iter().filter(|c| c.cap.finger == "Thumb").map(|c| normal(c)).collect();
	let finger_n: Vec<V3> = on.iter().filter(|c| FINGERS.contains(&c.cap.finger.as_str())).map(|c| normal(c)).collect();
	let mean = |v: &[V3]| (!v.is_empty()).then(|| norm(v.iter().fold([0.0; 3], |a, b| add(a, *b))));
	let (tn, fnn) = (mean(&thumb_n), mean(&finger_n));
	let opposed = matches!((tn, fnn), (Some(a), Some(b)) if deg_between(a, b) >= OPPOSE);
	let enclosed = on.iter().enumerate().any(|(i, a)| on[i + 1..].iter().any(|b| deg_between(normal(a), normal(b)) >= ENCLOSE));
	if !h.rests && !opposed && !enclosed {
		let d = hull_distance(c0, &under);
		if d > SUPPORT_TOL {
			push("SUPPORT", format!("{} not supported", h.id), f, jm::min(1.0, d), SUPPORT_TOL);
		}
	}
}

/// FINGER_PEN, FINGER_GAP, PALM_OFF, PALM_GAP, TIPS_OFF and SUPPORT issues of every held span (frames index out.frames).
pub fn grasp_checks(sk: &Skeleton, out: &dyn Out) -> Vec<Issue> {
	// fix.grasp false is judged too: the hand that keeps its preset grip is what its hint turns grasp back on for
	if matches!(get(out.spec(), "fix"), Value::Bool(false)) {
		return Vec::new();
	}
	let mut issues = Vec::new();
	let f0 = out.f0();
	let n = out.frames().len() as i64;
	let mut push = |kind: &str, msg: String, i: i64, value: f64, limit: f64| issues.push(Issue::new(kind, msg, i, value, limit));
	// what is under a held object, once a frame for both hands (read only for a support hold)
	let mut gaps: Vec<((String, i64), f64)> = Vec::new();
	for h in held_spans(out) {
		let mut f = jm::max(h.from, f0 as f64);
		let hi = jm::min(h.to, (f0 + n - 1) as f64);
		while f <= hi {
			let fi = f as i64;
			f += 1.0;
			if !h.held(out, fi) {
				continue;
			}
			let entries = entries_at(out, &h.id, fi);
			if entries.is_empty() {
				continue;
			}
			let id = h.id.clone();
			let mut clear = || {
				let lo = jm::max(0.0, (fi - SUPPORT_LEAD) as f64) as i64;
				let top = jm::min((out.frame_count() - 1) as f64, (fi + SUPPORT_LEAD) as f64) as i64;
				for g in lo..=top {
					let gap = match gaps.iter().find(|(k, _)| k.0 == id && k.1 == g) {
						Some((_, v)) => *v,
						None => {
							let v = clearance_at(out, &id, g, None);
							gaps.push(((id.clone(), g), v));
							v
						}
					};
					if gap < SUPPORT_SLIDE {
						return false;
					}
				}
				true
			};
			frame_issues(out, sk, &out.frames()[(fi - f0) as usize].s, &h, &entries, &mut push, fi - f0, &mut clear);
		}
	}
	issues
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn hulls_and_bars() {
		let pts = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]];
		assert_eq!(hull_distance([0.5, 3.0, 0.5], &pts), 0.0);
		assert!((hull_distance([2.0, 0.0, 0.5], &pts) - 1.0).abs() < 1e-12);
		assert!((hull_distance([0.0, 0.0, 2.0], &[[0.0, 0.0, 0.0]]) - 2.0).abs() < 1e-12);
		assert_eq!(hull_distance([0.0; 3], &[]), f64::INFINITY);
		assert_eq!(monotone_hull(&[[0.0, 0.0], [2.0, 0.0], [1.0, 0.0], [1.0, 1.0]]), vec![[0.0, 0.0], [2.0, 0.0], [1.0, 1.0]]);
		let bar = cc_doc::json::parse(r#"{"half":[0.4,0.02,0.02]}"#).unwrap();
		let can = cc_doc::json::parse(r#"{"half":[0.03,0.06,0.03]}"#).unwrap();
		assert!(is_bar(&bar));
		assert!(!is_bar(&can));
	}
}
