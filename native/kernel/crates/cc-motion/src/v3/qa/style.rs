//! qa/style.js. Style quantities: how fast a joint moves, how hard it speeds up, how far the centre of mass leaves the
//! feet and how deep a knee or elbow bends. They depend on what the motion is for (a bat swing moves the wrists at 9
//! m/s), so QA measures them (output.observations) and does not judge them. A spec that names a style limit in
//! checks.limits asks for that quantity to be a check again: speedCore/speedLimb -> SPEED, accCore/accLimb -> ACC, knee
//! -> KNEE (bend), balance -> BALANCE. A pop is not style: one frame whose acceleration stands out from the frames
//! around it is an artifact (a step key, a pole flip, a snapped anchor), so POP stays a QA error, and so is a FLOAT: the
//! body off the ground without falling (floatChecks). A pop is a spike, not a large value: a hard but continuous
//! acceleration (a swing's launch) is style. See docs/motion-api-v3.1.md C13.
use super::relaxed::relaxed_checks;
use super::seam_b::{cm, fx, fxn, has_own, ix, items, js_str, nn, ns, num, obj, truthy, Balance, Frame, Issue, JsVal, Out, Pose, Sk, V3};
use super::support::skin_carries;
use crate::math as jm;

const SPEED_JOINTS: [&str; 10] = ["Hips", "Head", "LeftHand", "RightHand", "LeftFoot", "RightFoot", "LeftLeg", "RightLeg", "LeftForeArm", "RightForeArm"];
const CORE: [&str; 2] = ["Hips", "Head"];
const BENDS: [[&str; 4]; 4] = [
	["knee_l", "LeftUpLeg", "LeftLeg", "LeftFoot"],
	["knee_r", "RightUpLeg", "RightLeg", "RightFoot"],
	["elbow_l", "LeftArm", "LeftForeArm", "LeftHand"],
	["elbow_r", "RightArm", "RightForeArm", "RightHand"],
];
/// A pop's acceleration is more than this many times the level around it (popLevel).
const POP_RATIO: f64 = 2.0;
/// FLOAT: the share of gravity an airborne run may miss (0.75: the hips fall at a quarter of g).
pub const FLOAT_LIMIT: f64 = 0.75;
/// Peak speed (m/s) under which a joint counts as still and peaks leaves it out.
const STILL: f64 = 0.05;
fn r2(x: f64) -> f64 {
	jm::round(x * 100.0) / 100.0
}

/// One SPEED_JOINT's speed v[f] (m/frame, from f-1), acceleration a[f] (m/frame^2, from f-2) and its vector A[f].
pub struct Kin {
	pub j: &'static str,
	pub core: bool,
	pub v: Vec<f64>,
	pub a: Vec<f64>,
	pub big_a: Vec<V3>,
}

/// Per SPEED_JOINT: speed v[f], acceleration a[f] and its vector A[f]; 0 where undefined. The JS reads out.frames
/// only (fix/reach-body.js passes { frames }): the frames are the argument here.
pub fn kinematics(sk: &dyn Sk, f: &[Frame]) -> Vec<Kin> {
	let n = f.len();
	SPEED_JOINTS.iter().map(|&j| {
		let b = ix(sk, j);
		let x: Vec<V3> = f.iter().map(|fr| fr.s.p[b]).collect();
		let (mut v, mut a, mut big_a) = (vec![0.0; n], vec![0.0; n], vec![[0.0; 3]; n]);
		for q in 1..n {
			v[q] = cm::len(cm::sub(x[q], x[q - 1]));
		}
		for q in 2..n {
			big_a[q] = cm::sub(cm::sub(x[q], x[q - 1]), cm::sub(x[q - 1], x[q - 2]));
			a[q] = cm::len(big_a[q]);
		}
		Kin { j, core: CORE.contains(&j), v, a, big_a }
	}).collect()
}

/// The acceleration level around frame f that a pop is measured against (m/frame^2), the larger of
///   far    the largest acceleration 2 and 3 frames away. A one-frame event shows in up to three neighbouring frames
///          (a step key in f and f+1, a one-frame glitch in f-1..f+1), so the frames next to f are not read here;
///   burst  what the frames next to f carry in f's own direction, less what the other one turns back. At 24 fps a
///          hard move gathers its acceleration into 2 or 3 frames that all push the same way (a swing's launch, the
///          hips turning round): a burst, not a pop, however hard. A glitch pushes back on both sides (+1, -2, +1), a
///          step on one (+1, -1), and a jitter turns back on one side as the other follows (+, -, -, +): those carry
///          none.
fn pop_level(k: &Kin, f: usize) -> f64 {
	let n = k.a.len() as i64;
	let fi = f as i64;
	let mut far = 0.0;
	for q in [fi - 3, fi - 2, fi + 2, fi + 3] {
		if q >= 2 && q < n {
			far = jm::max(far, k.a[q as usize]);
		}
	}
	let along: Vec<f64> = if k.a[f] > 0.0 {
		[fi - 1, fi + 1].into_iter().filter(|&q| q >= 2 && q < n).map(|q| cm::dot(k.big_a[q as usize], k.big_a[f]) / k.a[f]).collect()
	} else {
		Vec::new()
	};
	if along.is_empty() {
		return far;
	}
	let mut low = along.clone();
	low.insert(0, 0.0);
	jm::max(far, jm::max_of(&along) + jm::min_of(&low))
}

/// True when k.a[f] (m/frame^2) is a pop: above floor and POP_RATIO times popLevel(k, f).
pub fn is_pop(k: &Kin, f: usize, floor: f64) -> bool {
	k.a[f] > floor && k.a[f] > POP_RATIO * pop_level(k, f)
}

/// The push every check uses: push(kind, msg, f, value, limit).
pub type Push<'a> = &'a mut dyn FnMut(&str, String, i64, f64, f64);

/// Hard POP issues (limits L: accCore, accLimb are the floor).
pub fn pop_checks(sk: &dyn Sk, frames: &[Frame], l: &JsVal, push: Push) {
	for k in kinematics(sk, frames) {
		let floor = nn(l.get(if k.core { "accCore" } else { "accLimb" }), f64::NAN);
		for f in 2..k.a.len() {
			if is_pop(&k, f, floor) {
				push("POP", format!("{} accel {} cm/f^2 in one frame", k.j, fx(k.a[f] * 100.0, 2)), f as i64, k.a[f], floor);
			}
		}
	}
}

/// Trunk capsules that rest a body on the floor (lying, sitting on it): within this of the floor, the floor carries it.
const FLOOR_REST: [&str; 3] = ["hips", "torso_lo", "torso_hi"];
const FLOOR_TOL: f64 = 0.04;
/// True when the floor under the trunk or a declared support (checks.supports) carries the body at frame f.
fn supported(out: &dyn Out, f: i64, supports: &[JsVal]) -> bool {
	let sk = out.sk();
	let p = &out.frames()[f as usize].s.p;
	let caps = out.capsules_for(sk);
	if caps.iter().any(|c| FLOOR_REST.contains(&c.part.as_str()) && jm::min(p[ix(sk, &c.a)][1], p[ix(sk, &c.b)][1]) - c.r < FLOOR_TOL) {
		return true;
	}
	supports.iter().any(|sp| {
		let all = out.objects_at(f);
		let bx = all.get(&js_str(sp.get("object")));
		let part = if sp.get("part").is_nullish() { "hips".to_string() } else { js_str(sp.get("part")) };
		let Some(cap) = caps.iter().find(|c| c.part == part) else { return false };
		truthy(bx) && jm::min_of(&out.seg_points(p[ix(sk, &cap.a)], p[ix(sk, &cap.b)]).into_iter().map(|q| out.sd_box(q, bx)).collect::<Vec<_>>()) - cap.r < nn(sp.get("tol"), 0.04)
	})
}

/// Per frame: None where a declared support carries the body, else balanceAt (com.js): Air with no foot on the
/// ground, or the margin in metres: how far the mass-weighted centre of mass sits inside the support polygon of the
/// feet on the ground, the floor or an object's top (ground.js; < 0: outside it).
pub fn balance_frames(out: &dyn Out, supports: &JsVal) -> Vec<Option<Balance>> {
	let sp = items(supports);
	(0..out.frames().len() as i64).map(|f| if supported(out, f, sp) { None } else { Some(out.balance_at(f)) }).collect()
}

/// True when a hand rests on the ground at frame f: its wrist or knuckles within HAND_DOWN of the ground under them.
const HAND_DOWN: f64 = 0.06;
fn hand_down(out: &dyn Out, f: i64) -> bool {
	let sk = out.sk();
	let p = &out.frames()[f as usize].s.p;
	["Left", "Right"].iter().any(|s| [format!("{}Hand", s), format!("{}HandMiddle1", s)].iter().any(|j| match sk.index(j) {
		Some(b) => p[b][1] - out.ground_y(f, p[b]) < HAND_DOWN,
		None => false,
	}))
}

/// Runs [a, b] (indexes of out.frames) with both soles 2 cm or more above the ground (ground.js), no hand on it, no
/// declared support and no skin on a surface (support.js: a knee, the back or a forearm on the floor, a hand on a bar).
/// skin false leaves the skin out: a hand within 5 cm of a box then does not end a flight (the v4 qa's ballistic runs,
/// air.js).
pub fn air_runs(out: &dyn Out, supports: &JsVal, skin: bool) -> Vec<(i64, i64)> {
	let n = out.frames().len() as i64;
	let sp = items(supports);
	let air: Vec<bool> = (0..n).map(|f| {
		["Left", "Right"].iter().all(|s| {
			let g = out.ground_sole(f, s);
			jm::min(g.heel[1], g.ball[1]) >= 0.02
		}) && !hand_down(out, f) && !supported(out, f, sp) && !(skin && skin_carries(out, f))
	}).collect();
	let mut runs = Vec::new();
	let mut a = 0;
	while a < n {
		if !air[a as usize] {
			a += 1;
			continue;
		}
		let mut b = a;
		while b + 1 < n && air[(b + 1) as usize] {
			b += 1;
		}
		runs.push((a, b));
		a = b + 1;
	}
	runs
}

/// The share of gravity the hips miss over air run [a, b] (indexes of out.frames): 1 - (speed in - speed out) / frames / g.
pub fn missing_fall(out: &dyn Out, a: i64, b: i64) -> f64 {
	let f = out.frames();
	let n = f.len() as i64;
	let hips = ix(out.sk(), "Hips");
	let fps = out.fps().unwrap_or(24.0);
	let g = 9.81 / (fps * fps);
	let y = |q: i64| f[jm::max(0.0, jm::min((n - 1) as f64, q as f64)) as usize].s.p[hips][1];
	let vin = if a > 0 { y(a) - y(a - 1) } else { y(a + 1) - y(a) };
	let vout = if b < n - 1 { y(b + 1) - y(b) } else { y(b) - y(b - 1) };
	1.0 - (vin - vout) / ((b - a + 1) as f64) / g
}

/// floatChecks(out, checks) with its default runs: airRuns(out, checks.supports).
pub fn float_checks_of(out: &dyn Out, checks: &JsVal) -> Vec<Issue> {
	float_checks(out, &air_runs(out, checks.get("supports"), true))
}

/// Hard FLOAT issues: 4 or more frames off the ground (airRuns) in which the hips do not fall. A jump or a drop is
/// ballistic: over the run the hips' vertical speed drops by gravity (the speed into the run minus the speed out of it,
/// per frame, is g). A body held up by nothing keeps it; under a quarter of g is a float. value = the share of g
/// missing (1 = no fall).
pub fn float_checks(out: &dyn Out, runs: &[(i64, i64)]) -> Vec<Issue> {
	let f0 = out.f0();
	let mut issues = Vec::new();
	for &(a, b) in runs {
		if b - a + 1 < 4 {
			continue;
		}
		let missing = missing_fall(out, a, b);
		if missing <= FLOAT_LIMIT {
			continue;
		}
		for f in a..=b {
			issues.push(Issue::new("FLOAT", format!("no foot on the ground f{}-f{}, hips fall at {}% of g", a + f0, b + f0, ns(jm::round(jm::max(0.0, 1.0 - missing) * 100.0))), f, fxn(missing, 4), FLOAT_LIMIT));
		}
	}
	issues
}

fn bend_at(sk: &dyn Sk, s: &Pose, bend: &[&str; 4]) -> f64 {
	let p = |j: &str| s.p[ix(sk, j)];
	cm::angle(cm::sub(p(bend[2]), p(bend[1])), cm::sub(p(bend[3]), p(bend[2])))
}

/// The style checks the spec opted into by naming their limit in checks.limits (own keys only); L is QA_LIMITS merged
/// with them. Issues as generalChecks makes them (f indexes out.frames).
pub fn style_checks(sk: &dyn Sk, out: &dyn Out, checks: &JsVal, l: &JsVal) -> Vec<Issue> {
	let own = checks.get("limits");
	let on = |k: &str| has_own(own, k);
	let lim = |k: &str| nn(l.get(k), f64::NAN);
	let mut issues = Vec::new();
	let mut push = |kind: &str, msg: String, f: i64, value: f64, limit: f64| issues.push(Issue::new(kind, msg, f, fxn(value, 4), limit));
	for k in kinematics(sk, out.frames()) {
		let (vk, ak) = if k.core { ("speedCore", "accCore") } else { ("speedLimb", "accLimb") };
		for f in 1..k.v.len() {
			if on(vk) && k.v[f] > lim(vk) {
				push("SPEED", format!("{} {} cm/frame", k.j, fx(k.v[f] * 100.0, 1)), f as i64, k.v[f], lim(vk));
			}
			// a pop is already a POP group
			if on(ak) && f > 1 && k.a[f] > lim(ak) && !is_pop(&k, f, lim(ak)) {
				push("ACC", format!("{} accel {} cm/f^2", k.j, fx(k.a[f] * 100.0, 2)), f as i64, k.a[f], lim(ak));
			}
		}
	}
	if on("knee") {
		for (f, fr) in out.frames().iter().enumerate() {
			for bend in &BENDS[..2] {
				let deg = bend_at(sk, &fr.s, bend);
				if deg > lim("knee") {
					push("KNEE", format!("{} knee bent {}deg", if bend[0] == "knee_l" { "Left" } else { "Right" }, fx(deg, 0)), f as i64, deg, lim("knee"));
				}
			}
		}
	}
	if on("balance") {
		for (f, b) in balance_frames(out, checks.get("supports")).into_iter().enumerate() {
			match b {
				Some(Balance::Air) => push("BALANCE", "no foot on the ground".into(), f as i64, 0.0, 0.0),
				// one subject whatever the direction: a lean that swings from ahead to left stays one group; the hint says how far and which way
				Some(Balance::Margin(m)) if -m > lim("balance") => push("BALANCE", "centre of mass outside the feet".into(), f as i64, -m, lim("balance")),
				_ => {}
			}
		}
	}
	issues
}

/// output.observations: measurements, not verdicts. Frames are absolute (out.f0 added).
/// { units, peaks: { <joint>: { speed: [m/s, f], accel: [m/s^2, f] } } (joints that move: STILL), balance: { min: [m,
/// f], outside?: [f0, f1], air?: [[f0, f1], ...] (at most 4 runs with both feet off the ground: the floor or an
/// object's top) }, bend: { knee_l: [deg, f], ... }, relaxed?: [line] (relaxed.js: the limits raised past their
/// defaults, the declared supports that carry nothing true) }
pub fn observe_motion(sk: &dyn Sk, out: &dyn Out, checks: &JsVal) -> JsVal {
	let f0 = out.f0();
	let fps = out.fps().unwrap_or(24.0);
	let peak = |arr: &[f64], k: f64| {
		let mut at = 0;
		for f in 1..arr.len() {
			if arr[f] > arr[at] {
				at = f;
			}
		}
		[jm::round(arr[at] * k * 100.0) / 100.0, (at as i64 + f0) as f64]
	};
	let pair = |p: [f64; 2]| JsVal::array(vec![num(p[0]), num(p[1])]);
	let peaks: Vec<(String, JsVal)> = kinematics(sk, out.frames()).into_iter().filter_map(|k| {
		let speed = peak(&k.v, fps);
		let accel = peak(&k.a, fps * fps);
		(speed[0] >= STILL).then(|| (k.j.to_string(), obj(vec![("speed", pair(speed)), ("accel", pair(accel))])))
	}).collect();
	let margins = balance_frames(out, checks.get("supports"));
	let span = |test: &dyn Fn(&Option<Balance>) -> bool| {
		let fs: Vec<i64> = margins.iter().enumerate().filter(|(_, m)| test(m)).map(|(f, _)| f as i64 + f0).collect();
		if fs.is_empty() { None } else { Some([fs[0], fs[fs.len() - 1]]) }
	};
	let air: Vec<JsVal> = air_runs(out, checks.get("supports"), true).into_iter().take(4).map(|(a, b)| JsVal::array(vec![num((a + f0) as f64), num((b + f0) as f64)])).collect();
	let mut min: Option<[f64; 2]> = None;
	for (f, m) in margins.iter().enumerate() {
		if let Some(Balance::Margin(m)) = m {
			if min.is_none_or(|x| *m < x[0]) {
				min = Some([r2(*m), (f as i64 + f0) as f64]);
			}
		}
	}
	let outside = span(&|m| matches!(m, Some(Balance::Margin(x)) if *x < 0.0));
	let bend: Vec<(String, JsVal)> = BENDS.iter().map(|b| {
		let mut best = [0.0, f0 as f64];
		for (f, fr) in out.frames().iter().enumerate() {
			let d = bend_at(sk, &fr.s, b);
			if d > best[0] {
				best = [d, (f as i64 + f0) as f64];
			}
		}
		(b[0].to_string(), JsVal::array(vec![num(jm::round(best[0])), num(best[1])]))
	}).collect();
	let relaxed = relaxed_checks(out, checks);
	let mut balance: Vec<(String, JsVal)> = vec![("min".into(), min.map(pair).unwrap_or(JsVal::Null))];
	if let Some([a, b]) = outside {
		balance.push(("outside".into(), JsVal::array(vec![num(a as f64), num(b as f64)])));
	}
	if !air.is_empty() {
		balance.push(("air".into(), JsVal::array(air)));
	}
	let mut res = vec![
		("units".to_string(), JsVal::Str("[value, frame]; speed m/s, accel m/s^2, balance m inside the feet (< 0 outside), bend deg (0 straight)".into())),
		("peaks".to_string(), JsVal::object(peaks)),
		("balance".to_string(), JsVal::object(balance)),
		("bend".to_string(), JsVal::object(bend)),
	];
	if !relaxed.is_empty() {
		res.push(("relaxed".into(), JsVal::array(relaxed.into_iter().map(JsVal::Str).collect())));
	}
	JsVal::object(res)
}

/// Per frame, how many times too fast the motion is by what QA reports (fix/retime.js): a pop against its
/// surroundings (square root: acceleration falls with the square of the stretch) and the speed or acceleration limits
/// the spec opted into. L = QA_LIMITS merged with own.
pub fn speed_excess(sk: &dyn Sk, out: &dyn Out, own: &JsVal, l: &JsVal) -> Vec<f64> {
	let on = |k: &str| has_own(own, k);
	let lim = |k: &str| nn(l.get(k), f64::NAN);
	let mut e = vec![0.0; out.frames().len()];
	for k in kinematics(sk, out.frames()) {
		let (vk, ak) = if k.core { ("speedCore", "accCore") } else { ("speedLimb", "accLimb") };
		for f in 1..k.v.len() {
			if on(vk) {
				e[f] = jm::max(e[f], k.v[f] / lim(vk));
			}
			if f < 2 {
				continue;
			}
			if is_pop(&k, f, lim(ak)) {
				e[f] = jm::max(e[f], jm::sqrt(k.a[f] / jm::max(lim(ak), POP_RATIO * pop_level(&k, f))));
			}
			if on(ak) {
				e[f] = jm::max(e[f], jm::sqrt(k.a[f] / lim(ak)));
			}
		}
	}
	e
}

#[cfg(test)]
mod tests {
	use super::*;
	fn kin(a: Vec<f64>, big_a: Vec<V3>) -> Kin {
		Kin { j: "Hips", core: true, v: vec![0.0; a.len()], a, big_a }
	}
	#[test]
	fn pops() {
		// a one-frame glitch (+1, -2, +1) on a still joint is a pop; a burst (+, +, +) is not
		let big = vec![[0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3], [0.01, 0.0, 0.0], [-0.02, 0.0, 0.0], [0.01, 0.0, 0.0], [0.0; 3], [0.0; 3], [0.0; 3]];
		let k = kin(big.iter().map(|v| cm::len(*v)).collect(), big.clone());
		assert_eq!(pop_level(&k, 5), 0.0);
		assert!(is_pop(&k, 5, 0.015));
		let burst = vec![[0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3], [0.02, 0.0, 0.0], [0.02, 0.0, 0.0], [0.02, 0.0, 0.0], [0.0; 3], [0.0; 3], [0.0; 3]];
		let b = kin(burst.iter().map(|v| cm::len(*v)).collect(), burst.clone());
		assert!((pop_level(&b, 5) - 0.02).abs() < 1e-12);
		assert!(!is_pop(&b, 5, 0.015));
	}
}
