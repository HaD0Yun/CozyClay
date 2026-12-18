//! fix/ballistic.js. Ballistic fix (spec.fix.ballistic, #1124): off the ground nothing but gravity acts on the body, so
//! its centre of mass rides a parabola between takeoff and landing and its horizontal speed stays the same. Per flight
//! (qa/flight-checks.js flights), anchored at the frame just before takeoff (A) and the frame just after landing (B), the
//! whole body moves by the difference each frame: vertical, the gravity parabola through the centre of mass at A and B
//! (qa/ballistic.js ballisticArc, g fixed); horizontal, the straight line from A to B at constant speed. The whole body is
//! the root and every world target that rides it (the ankle and wrist targets), so the limbs keep their pose and the
//! frames are solved again. A run whose hips do not fall (FLOAT) is a staging error and stays for QA's arc hint; a run
//! that needs more than MAX_FIX (0.5 m), or whose arc enters what the frames before the flight fixes stayed out of or
//! misses a goal they met (flight_gate.rs), keeps its frames and is reported instead (skipped: the apex an N-frame flight
//! has, g N^2 / 8, and the frames the hips' own apex fits, sqrt(8 h / g)).

use cc_doc::Value;

use super::ease::round4;
use super::ext::{hyp, max_of, Host, FLOAT_LIMIT, MAX_FIX, MIN_RUN, V3};
use super::flight_gate::Gate;
use super::take::{js, n, obj, s, span, v3, vv, Out};
use crate::math as jm;

/// floats(out, a, b): true when flight [a, b] is a FLOAT the fixes leave for QA's arc hint: MIN_RUN frames or more whose
/// hips miss more than FLOAT_LIMIT of g.
pub fn floats<H: Host>(host: &H, out: &Out<H::X>, a: i64, b: i64) -> bool {
	b - a + 1 >= MIN_RUN && host.missing_fall(out, a, b) > FLOAT_LIMIT
}

/// Metres: a sole point (heel, ball, toe tip) or a hand bone this near a support top (qa/ground.js groundY) touches it.
const TOUCH: f64 = 0.02;

/// touches(out, i): a sole or hand point of frame index i within TOUCH of the support top under it.
fn touches<H: Host>(host: &H, out: &Out<H::X>, i: i64) -> bool {
	for side in ["Left", "Right"] {
		let sp = host.ground_sole(out, i, side);
		if [sp.heel, sp.ball, sp.tip].iter().any(|p| p[1] < TOUCH) {
			return true;
		}
	}
	let p = &out.frames[i as usize].s.p;
	out.sk().index.iter().any(|(j, &b)| (j.starts_with("LeftHand") || j.starts_with("RightHand")) && p[b][1] - host.ground_y(out, i, p[b]) < TOUCH)
}

/// notAnchored(out, a, b): why a flight of under MIN_RUN frames has no takeoff or landing the arc may anchor on, or None.
fn not_anchored<H: Host>(host: &H, out: &Out<H::X>, a: i64, b: i64) -> Option<String> {
	if b - a + 1 >= MIN_RUN {
		return None;
	}
	let f0 = out.f0;
	let on: Vec<i64> = (a..=b).filter(|f| touches(host, out, *f)).collect();
	let t = js(TOUCH);
	if !touches(host, out, a - 1) {
		return Some(format!("f{} before it touches no support (a sole or hand point within {t} m of its top): the body is in the air already", a - 1 + f0));
	}
	if !touches(host, out, b + 1) {
		return Some(format!("f{} after it touches no support (a sole or hand point within {t} m of its top): the body is still in the air", b + 1 + f0));
	}
	if on.is_empty() {
		None
	} else {
		Some(format!("a sole or hand point is within {t} m of a support top on {} inside it", on.iter().map(|f| format!("f{}", f + f0)).collect::<Vec<_>>().join(", ")))
	}
}

/// RIDERS: the channels that are world points riding the body, moved with the root.
pub const RIDERS: [&str; 5] = ["root", "foot_l", "foot_r", "hand_l", "hand_r"];

/// shiftFrame(baked, f, d): moves every rider of absolute frame f by d.
fn shift_frame<X: Clone>(out: &mut Out<X>, f: i64, d: V3) {
	for ch in RIDERS {
		if let Some(track) = out.baked.get_mut(ch) {
			if let Some(v) = track.get(f as usize).and_then(v3) {
				track[f as usize] = vv([v[0] + d[0], v[1] + d[1], v[2] + d[2]]);
			}
		}
	}
}

/// g in m per frame^2.
fn gravity<X: Clone>(out: &Out<X>) -> f64 {
	let fps = out.fps.unwrap_or(24.0);
	9.81 / (fps * fps)
}

/// arcShift(out, a, b): the shift per frame a..b that puts the centre of mass on the parabola, or None without an arc.
fn arc_shift<H: Host>(host: &H, out: &Out<H::X>, a: i64, b: i64) -> Option<Vec<V3>> {
	let (fa, fb) = (a - 1, b + 1);
	let g = gravity(out);
	let c: Vec<V3> = (fa..=fb).map(|f| host.body_centre(out, &out.frames[f as usize].s)).collect();
	let ys: Vec<f64> = c.iter().map(|p| p[1]).collect();
	let delta = host.ballistic_arc(&ys, 1, b - a + 1, g, f64::INFINITY)?;
	let (first, last) = (c[0], c[c.len() - 1]);
	Some(
		delta
			.iter()
			.enumerate()
			.map(|(i, dy)| {
				let t = (i as f64 + 1.0) / ((fb - fa) as f64);
				let p = c[i + 1];
				[first[0] + (last[0] - first[0]) * t - p[0], *dy, first[2] + (last[2] - first[2]) * t - p[2]]
			})
			.collect(),
	)
}

/// ballisticFix(out, engine, runs, gate, prev): puts the centre of mass of each flight on its parabola. `prev`, the
/// report of an earlier pass over the same runs (before fix.spin), joins this one.
pub fn ballistic_fix<H: Host>(out: &mut Out<H::X>, engine: &mut H, runs: &[(i64, i64)], gate: &Gate, prev: Option<&Value>) -> Option<Value> {
	let f0 = out.f0;
	let g = gravity(out);
	let done: Vec<String> = super::take::list(prev.and_then(|p| p.get("at"))).iter().filter_map(|x| x.as_str().map(String::from)).collect();
	let mut at: Vec<String> = vec![];
	let mut skipped: Vec<Value> = vec![];
	let mut frames = 0i64;
	let mut max = prev.and_then(|p| p.get("max")).and_then(|x| x.as_f64()).unwrap_or(0.0);
	let mut skip = |a: i64, b: i64, worst: f64, c: &[f64], why: Vec<(&str, Value)>| -> f64 {
		let nn = (b - a + 2) as f64;
		let h = jm::max_of(c) - c[0];
		let mut fields = vec![
			("at", s(span(a + f0, b + f0))),
			("off", n(round4(worst))),
			("apex", n(round4(g * nn * nn / 8.0))),
			("fits", n(if h > 0.0 { jm::round(jm::sqrt(8.0 * h / g)) } else { 0.0 })),
		];
		fields.extend(why);
		skipped.push(obj(fields));
		0.0
	};
	let heights = |host: &H, out: &Out<H::X>, a: i64, b: i64| -> Vec<f64> { (a - 1..=b + 1).map(|f| host.body_centre(out, &out.frames[f as usize].s)[1]).collect() };
	for &(a, b) in runs {
		let label = span(a + f0, b + f0);
		// move(a, b)
		let worst = 'mv: {
			if floats(engine, out, a, b) {
				break 'mv 0.0;
			}
			let Some(d) = arc_shift(engine, out, a, b) else { break 'mv 0.0 };
			let worst = max_of(d.iter().map(|v| hyp(*v)));
			if worst > MAX_FIX {
				let hs = heights(engine, out, a, b);
				break 'mv skip(a, b, worst, &hs, vec![]);
			}
			let loose = if worst < 1e-4 { None } else { not_anchored(engine, out, a, b) };
			if let Some(loose) = loose {
				let hs = heights(engine, out, a, b);
				break 'mv skip(a, b, worst, &hs, vec![("contact", s(loose))]);
			}
			if worst < 1e-4 {
				break 'mv 0.0;
			}
			let fs: Vec<i64> = (0..=(b - a)).map(|i| a + f0 + i).collect();
			let was: Vec<Vec<Option<Value>>> = fs.iter().map(|f| RIDERS.iter().map(|ch| out.baked.get(*ch).and_then(|t| t.get(*f as usize)).cloned()).collect()).collect();
			for (i, v) in d.iter().enumerate() {
				shift_frame(out, fs[i], *v);
			}
			engine.solve(out, &fs);
			let Some(hit) = gate.hit(engine, out, a, b) else { break 'mv worst };
			// the very values go back
			for (i, f) in fs.iter().enumerate() {
				for (k, ch) in RIDERS.iter().enumerate() {
					if let Some(v) = &was[i][k] {
						if v.as_arr().is_some() {
							out.baked.get_mut(*ch).unwrap()[*f as usize] = v.clone();
						}
					}
				}
			}
			engine.solve(out, &fs);
			let hs = heights(engine, out, a, b);
			skip(a, b, worst, &hs, hit.fields())
		};
		if (worst == 0.0 || worst.is_nan()) && !done.contains(&label) {
			continue;
		}
		at.push(label);
		frames += b - a + 1;
		max = jm::max(max, worst);
	}
	if at.is_empty() && skipped.is_empty() {
		return None;
	}
	let mut fields = vec![("runs", n(at.len() as f64)), ("frames", n(frames as f64)), ("max", n(round4(max))), ("at", Value::Arr(at.iter().map(|x| s(x.clone())).collect()))];
	let some = !skipped.is_empty();
	if some {
		fields.push(("skipped", Value::Arr(skipped)));
	}
	let how = format!(
		"the centre of mass follows the gravity parabola between takeoff and landing at constant horizontal speed{}",
		if some {
			format!("; runs past {} m, or whose arc enters what the keyed flight did not (into) or loses a goal it met (lost) or adds a POP over POP_HARD on its push-off or impact (pops), or a flight under 4 frames whose frame before or after touches no support or whose own frames touch one (contact), keep their frames and are reported (apex g N^2 / 8 for N frames; fits: the frames the keyed apex needs)", js(MAX_FIX))
		} else {
			String::new()
		}
	);
	fields.push(("how", s(how)));
	Some(obj(fields))
}
