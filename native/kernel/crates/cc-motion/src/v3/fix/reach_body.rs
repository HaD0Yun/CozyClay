//! fix/reach-body.js. Reach by the body (spec.fix.reach): a hand on a pinned target (a world anchor, or an anchor on a
//! scene object no hand carries, at half weight or more, or its own hand_l/r coordinates on IK) that the straight arm
//! misses by more than QA's reach limit brings the body to it instead of leaving REACH to the agent. Over each run of
//! such frames the body leans toward the target (spine_pitch forward, only for a target ahead and not above the
//! shoulder), the hips shift toward it and, for a low target, go down: one amount t in (0, 1] of LEAN deg, SHIFT m and
//! DROP m, the least that brings the hand within GOOD m at the run's worst frame with the elbow still bent, eased in and
//! out over EASE frames and following the weights that take the hand there. The feet stay on their keyed targets; a t is
//! refused when it puts a leg past its reach, takes the other hand further off its own target, or puts the body deeper
//! into the scene's bodies. The whole move is undone when it adds a one-frame pop (QA's own detector) where it eases in
//! or out, or when the misses over the run do not drop. One pass, each run once, a run's amount scaled down by what an
//! earlier run already added at its worst frame. Reported as fixed.reachBody: per run the side, frames, lean (deg),
//! shift [x, z] (m), drop (m) and the worst miss where the hand is fully on, before -> after.

use std::rc::Rc;

use cc_doc::Value;

use super::ease::round4;
use super::ext::{dot, len, limits_with, norm, side_of, sub, Host, V3};
use super::self_::text;
use super::take::{fields, list, n, num, num_or, obj, s, truthy, v3, vv, Frame, Out};
use crate::math as jm;

const GOOD: f64 = 0.01;
const BENT: f64 = 0.97;
const LEAN: f64 = 25.0;
const SHIFT: f64 = 0.08;
const DROP: f64 = 0.15;
const EASE: i64 = 10;
const GAP: i64 = 2;
const SLACK: f64 = 0.002;
const TRIES: [f64; 4] = [0.25, 0.5, 0.75, 1.0];

fn smooth(x: f64) -> f64 {
	x * x * (3.0 - 2.0 * x)
}

/// A hand keyed by hand_l/r world coordinates is pinned too (no anchor weight).
const COORDS: &str = "#hand";
/// coordsOf(c, k): hand_<k> when it is three finite numbers.
fn coords_of(c: &Value, k: &str) -> Option<V3> {
	let a = c.get(&format!("hand_{k}"))?.as_arr()?;
	if a.len() == 3 && a.iter().all(|x| x.as_finite().is_some()) {
		v3(c.get(&format!("hand_{k}"))?)
	} else {
		None
	}
}

/// pinned(ctx, c, k, f): the anchor that leads hand k at absolute frame f when it is pinned (world, or a scene object no
/// hand carries), COORDS for a hand on its keyed coordinates, else None.
fn pinned<H: Host>(host: &H, out: &Out<H::X>, c: &Value, k: &str, f: i64) -> Option<String> {
	if !(num(c, &format!("armw_{k}")).unwrap_or(f64::NAN) >= 0.5) {
		return None;
	}
	let mut best: Option<(f64, String)> = None;
	let mut sum = 0.0;
	for (ch, w) in fields(Some(c)) {
		let Some(rest) = ch.strip_prefix("w_") else { continue };
		if rest.len() < 3 || !rest.ends_with(&format!("_{k}")) {
			continue;
		}
		let name = &rest[..rest.len() - 2];
		let Some(w) = w.as_f64() else { continue };
		if w > 0.0 {
			sum += w;
		}
		if w >= 0.5 && best.as_ref().is_none_or(|b| w > b.0) {
			best = Some((w, name.to_string()));
		}
	}
	if let Some((_, name)) = &best {
		if let Some(a) = out.spec().path(&["anchors", name]) {
			let kind = a.get("kind").and_then(|x| x.as_str());
			let carried = || host.object_hand(out, &text(a.get("object")), f);
			return if kind == Some("world") || (kind == Some("object") && !carried()) { Some(name.clone()) } else { None };
		}
	}
	if sum <= 1e-6 && coords_of(c, k).is_some() {
		Some(COORDS.into())
	} else {
		None
	}
}

/// depthIn(out, f, k, object): how deep the body is in the scene at absolute frame f (the sum over QA's capsules), the
/// reaching hand against the object it reaches for left out.
fn depth_in<H: Host>(host: &H, out: &Out<H::X>, f: i64, k: &str, object: Option<&str>) -> f64 {
	let i = f - out.f0;
	let s_ = &out.frames[i as usize].s;
	let sk = out.sk();
	let scene = &out.ctx.scene.objects;
	let boxes: Vec<(String, super::take::ObjBox)> = host.objects_at(out, i).into_iter().filter(|(_, b)| b.half.is_some() && !b.ignore).collect();
	let target = |id: &str| object.is_some_and(|o| id == o || scene.get(id).is_some_and(|x| x.ancestors.iter().any(|a| a == o)));
	let mut sum = 0.0;
	for (part, a, b, r) in host.capsules_for(out) {
		let (Some(ia), Some(ib)) = (sk.at(&a), sk.at(&b)) else { continue };
		let pts = host.seg_points(s_.p[ia], s_.p[ib], 5);
		for (id, bx) in &boxes {
			if !(part == format!("hand_{k}") && target(id)) {
				let m = jm::min_of(&pts.iter().map(|p| host.sd_box(*p, bx)).collect::<Vec<_>>());
				sum += jm::max(0.0, r - m);
			}
		}
	}
	sum
}

/// popsIn(sk, frames, L): QA's one-frame pops over a run of frames: their summed excess past the floor.
fn pops_in<H: Host>(host: &H, out: &Out<H::X>, frames: &[Rc<Frame>], limits: &Value) -> f64 {
	host.pop_checks(out, frames, limits).iter().fold(0.0, |sum, (_, _, _, value, limit)| sum + (value - limit))
}

/// effector(sk, s, diag, eff): the point a fit's effector names: a prop point, or the joints' middle.
fn effector<X: Clone>(out: &Out<X>, fr: &Frame, eff: Option<&Value>) -> Option<V3> {
	if let Some(prop) = eff.and_then(|e| e.get("prop")).filter(|p| truthy(Some(p))) {
		let point = text(eff.and_then(|e| e.get("point")));
		return fr.diag.path(&["props", &text(Some(prop)), &point]).and_then(v3);
	}
	let sk = out.sk();
	let names: Vec<String> = match eff.and_then(|e| e.get("joints")).and_then(|j| j.as_arr()) {
		Some(js) => js.iter().map(|j| text(Some(j))).collect(),
		None => vec!["RightHandIndex2".into(), "RightHandMiddle2".into()],
	};
	let ps: Vec<V3> = names.iter().filter_map(|j| sk.at(j)).map(|i| fr.s.p[i]).collect();
	if ps.is_empty() {
		return None;
	}
	let l = ps.len() as f64;
	Some(ps.iter().fold([0.0; 3], |m, p| [m[0] + p[0] / l, m[1] + p[1] / l, m[2] + p[2] / l]))
}

/// runsOf(out, k, limit): runs [a, b] (absolute frames) where hand k misses a pinned target by more than limit.
fn runs_of<H: Host>(host: &H, out: &Out<H::X>, k: &str, limit: f64) -> Vec<(i64, i64)> {
	let mut runs: Vec<(i64, i64)> = vec![];
	let (miss, fold) = (format!("arm_miss_{k}"), format!("arm_fold_{k}"));
	for (i, fr) in out.frames.iter().enumerate() {
		let f = out.f0 + i as i64;
		if !(num(&fr.diag, &miss).unwrap_or(f64::NAN) > limit) || truthy(fr.diag.get(&fold)) || pinned(host, out, &fr.c, k, f).is_none() {
			continue;
		}
		match runs.last_mut() {
			Some(last) if f - last.1 <= GAP + 1 => last.1 = f,
			_ => runs.push((f, f)),
		}
	}
	// the hand is still short right after (it takes the object from there): the run goes on, up to EASE frames more
	let nf = out.n() as i64;
	let short = |f: i64| f >= out.f0 && f < out.f0 + nf && {
		let d = &out.frames[(f - out.f0) as usize].diag;
		num(d, &miss).unwrap_or(f64::NAN) > limit && !truthy(d.get(&fold))
	};
	for r in runs.iter_mut() {
		let mut i = 0;
		while i < EASE && short(r.1 + 1) {
			r.1 += 1;
			i += 1;
		}
	}
	runs
}

struct Trial {
	t: f64,
	miss: f64,
	ok: bool,
	bent: bool,
}

/// reachBody(out, engine).
pub fn reach_body<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let sk = out.ctx.sk.clone();
	let spec = out.ctx.spec.clone();
	let nn = out.frame_count;
	let f0 = out.f0;
	let limit = spec.path(&["checks", "limits", "reach"]).filter(|v| !v.is_null()).and_then(|v| v.as_f64()).unwrap_or(0.01);
	let (lo, hi) = (f0, f0 + out.n() as i64 - 1);
	let at = |out: &Out<H::X>, f: i64| out.frames[(f - f0) as usize].clone();
	let mut report: Vec<Value> = vec![];
	// what this fix added per frame, so overlapping runs (both hands) stay within one full amount
	let mut added_pitch = vec![0.0; nn];
	let mut added_move = vec![0.0; nn];
	let mut made: Vec<&str> = vec![];
	let limits = limits_with(spec.path(&["checks", "limits"]));
	for k in ["r", "l"] {
		for (a, b) in runs_of(engine, out, k, limit) {
			let arm = sk.i(&format!("{}Arm", side_of(k)));
			let sh = |out: &Out<H::X>, f: i64| at(out, f).s.p[arm];
			let target = |out: &Out<H::X>, engine: &H, f: i64| -> Option<V3> {
				let fr = at(out, f);
				match pinned(engine, out, &fr.c, k, f) {
					Some(name) if name == COORDS => coords_of(&fr.c, k),
					Some(name) => engine.resolve_anchor(out, &name, &fr, f),
					None => None,
				}
			};
			// measured where the hand is fully on it when the run has such frames: before, it is still on its way
			let full = |out: &Out<H::X>, engine: &H, f: i64| {
				let c = at(out, f).c.clone();
				let name = pinned(engine, out, &c, k, f);
				num(&c, &format!("armw_{k}")).unwrap_or(f64::NAN) >= 0.99
					&& (name.as_deref() == Some(COORDS) || num(&c, &format!("w_{}_{k}", name.as_deref().unwrap_or("null"))).unwrap_or(f64::NAN) >= 0.99)
			};
			let span: Vec<i64> = (a..=b).collect();
			let pick: Vec<i64> = if span.iter().any(|f| full(out, engine, *f)) { span.iter().copied().filter(|f| full(out, engine, *f)).collect() } else { span.clone() };
			let (mut fw, mut tt): (i64, Option<V3>) = (-1, None);
			for &f in &pick {
				if let Some(q) = target(out, engine, f) {
					if tt.is_none_or(|t| len(sub(q, sh(out, f))) > len(sub(t, sh(out, fw)))) {
						fw = f;
						tt = Some(q);
					}
				}
			}
			let Some(t_) = tt else { continue };
			let fr = at(out, fw);
			let (c, diag) = (fr.c.clone(), fr.diag.clone());
			let other = if k == "l" { "r" } else { "l" };
			let pin = pinned(engine, out, &c, k, fw);
			let fit = list(spec.get("fits")).iter().find(|ft| ft.get("side").and_then(|x| x.as_str()) == Some(k) && ft.get("anchor").and_then(|x| x.as_str()) == pin.as_deref()).cloned();
			let eff = fit.as_ref().and_then(|ft| effector(out, &fr, ft.get("effector")));
			let miss0 = jm::max(eff.map_or(0.0, |e| len(sub(e, t_))), num_or(&diag, &format!("arm_miss_{k}"), 0.0));
			// what the arm reaches with: the straight arm, and the effector's offset from the wrist when a fit names one
			let reach = engine.arm_reach(out, k) + eff.map_or(0.0, |e| len(sub(e, fr.s.p[sk.i(&format!("{}Hand", side_of(k)))])));
			let sv = sh(out, fw);
			let yaw = num_or(&c, "yaw", 0.0) * std::f64::consts::PI / 180.0;
			let fwd = [jm::sin(yaw), 0.0, jm::cos(yaw)];
			let flat = [t_[0] - sv[0], 0.0, t_[2] - sv[2]];
			let hd = if len(flat) > 1e-3 { norm(flat) } else { fwd };
			let lean = if dot(hd, fwd) > 0.3 && t_[1] < sv[1] + 0.1 { LEAN } else { 0.0 };
			let drop = DROP * jm::min(1.0, jm::max(0.0, (sv[1] - t_[1] - 0.2) / 0.4));
			let free = jm::max(0.0, 1.0 - jm::max(added_pitch[fw as usize] / LEAN, added_move[fw as usize] / SHIFT));
			if free == 0.0 || free.is_nan() {
				continue;
			}
			if !out.baked.contains_key("root") {
				let hips = sk.rest_world_pos[sk.i("Hips")];
				out.baked.insert("root".into(), vec![vv(hips); nn]);
				made.push("root");
			}
			if !out.baked.contains_key("spine_pitch") {
				out.baked.insert("spine_pitch".into(), vec![Value::Num(0.0); nn]);
				made.push("spine_pitch");
			}
			let root0 = out.baked["root"].clone();
			let pitch0 = out.baked["spine_pitch"].clone();
			let set = |out: &mut Out<H::X>, f: i64, t: f64| {
				let r = v3(&root0[f as usize]).unwrap_or([f64::NAN; 3]);
				out.baked.get_mut("root").unwrap()[f as usize] = vv([r[0] + hd[0] * SHIFT * t, r[1] - drop * t, r[2] + hd[2] * SHIFT * t]);
				let p = pitch0[f as usize].as_f64().unwrap_or(f64::NAN);
				out.baked.get_mut("spine_pitch").unwrap()[f as usize] = Value::Num(p + lean * t);
			};
			let unset = |out: &mut Out<H::X>, f: i64| {
				out.baked.get_mut("root").unwrap()[f as usize] = root0[f as usize].clone();
				out.baked.get_mut("spine_pitch").unwrap()[f as usize] = pitch0[f as usize].clone();
			};
			let leg_ok = |d: &Value, d0: &Value| {
				["l", "r"].iter().all(|q| !(num_or(d, &format!("leg_miss_{q}"), 0.0) > jm::max(num_or(d0, &format!("leg_miss_{q}"), 0.0), 5e-4) + SLACK))
			};
			let other_ok = |out: &Out<H::X>, d: &Value, d0: &Value| {
				!(num(&at(out, fw).c, &format!("armw_{other}")).unwrap_or(f64::NAN) > 0.5) || num_or(d, &format!("arm_miss_{other}"), 0.0) <= num_or(d0, &format!("arm_miss_{other}"), 0.0) + SLACK
			};
			let object = pin.as_deref().and_then(|p| spec.path(&["anchors", p, "object"])).and_then(|o| o.as_str()).map(String::from);
			let saved = at(out, fw);
			let depth0 = depth_in(engine, out, fw, k, object.as_deref());
			let trial = |out: &mut Out<H::X>, engine: &mut H, t: f64| -> Trial {
				set(out, fw, t);
				engine.solve(out, &[fw]);
				// enough: the target within BENT of the arm's reach, so the elbow stays a little bent
				let fr1 = at(out, fw);
				let e1 = fit.as_ref().and_then(|ft| effector(out, &fr1, ft.get("effector")));
				let miss = jm::max(e1.map_or(0.0, |e| len(sub(e, t_))), num_or(&fr1.diag, &format!("arm_miss_{k}"), 0.0));
				let ok = leg_ok(&fr1.diag, &diag) && other_ok(out, &fr1.diag, &diag) && depth_in(engine, out, fw, k, object.as_deref()) <= depth0 + SLACK;
				let bent = len(sub(t_, sh(out, fw))) <= BENT * reach;
				unset(out, fw);
				out.frames[(fw - f0) as usize] = saved.clone();
				Trial { t, miss, ok, bent }
			};
			let mut best: Option<Trial> = None;
			let mut prev = 0.0;
			for t in TRIES.map(|x| x * free) {
				let r = trial(out, engine, t);
				if !r.ok {
					break;
				}
				let (rm, rb, rt) = (r.miss, r.bent, r.t);
				if best.as_ref().is_none_or(|b| rm < b.miss) {
					best = Some(r);
				}
				if rm <= GOOD && rb {
					// the least amount that is enough
					let (mut x, mut y) = (prev, rt);
					for _ in 0..4 {
						let m = trial(out, engine, (x + y) / 2.0);
						if m.ok && m.miss <= GOOD && m.bent {
							y = m.t;
							best = Some(m);
						} else {
							x = m.t;
						}
					}
					break;
				}
				prev = t;
			}
			let Some(best) = best.filter(|b| b.miss < miss0 - GOOD) else { continue };
			// the body comes as the hand does, by the weights that take it to the target
			let w01 = |out: &Out<H::X>, ch: &str, f: i64| {
				let v = match out.baked.get(ch).and_then(|t| t.get(f as usize)) {
					None | Some(Value::Null) => 1.0,
					Some(Value::Num(x)) => *x,
					Some(_) => f64::NAN,
				};
				jm::min(1.0, jm::max(0.0, v))
			};
			let name = pin.clone().unwrap_or_else(|| "null".into());
			let weight_at = |out: &Out<H::X>, f: i64| {
				w01(out, &format!("armw_{k}"), f)
					* w01(out, &format!("w_{name}_{k}"), f)
					* if f >= a && f <= b { 1.0 } else { smooth(1.0 - (if f < a { a - f } else { f - b }) as f64 / (EASE + 1) as f64) }
			};
			let mut touched = vec![];
			for f in lo.max(a - EASE)..=hi.min(b + EASE) {
				let w = weight_at(out, f);
				set(out, f, best.t * w);
				touched.push(f);
			}
			let before: Vec<Rc<Frame>> = touched.iter().map(|f| at(out, *f)).collect();
			let depth_before: Vec<f64> = touched.iter().map(|f| depth_in(engine, out, *f, k, object.as_deref())).collect();
			engine.solve(out, &touched);
			// kept when QA's reach and the worst miss where the hand is fully on drop, and no leg or other hand lost its target
			let t0 = touched[0];
			let t_last = touched[touched.len() - 1];
			let was = |f: i64| before[(f - t0) as usize].clone();
			let gap_at = |out: &Out<H::X>, engine: &H, fr: &Frame, f: i64| {
				let q = target(out, engine, f);
				let e = match (&fit, q) {
					(Some(ft), Some(_)) => effector(out, fr, ft.get("effector")),
					_ => None,
				};
				jm::max(match (e, q) {
					(Some(e), Some(q)) => len(sub(e, q)),
					_ => 0.0,
				}, num_or(&fr.diag, &format!("arm_miss_{k}"), 0.0))
			};
			let sum_of = |get: &dyn Fn(i64) -> Rc<Frame>| span.iter().fold(0.0, |m, f| m + num_or(&get(*f).diag, &format!("arm_miss_{k}"), 0.0));
			let worst_of = |out: &Out<H::X>, engine: &H, get: &dyn Fn(i64) -> Rc<Frame>| jm::max_of(&pick.iter().map(|f| gap_at(out, engine, &get(*f), *f)).collect::<Vec<_>>());
			let depths: Vec<f64> = touched.iter().map(|f| depth_in(engine, out, *f, k, object.as_deref())).collect();
			// the frames around the move, as they were and as they are: the move may not add a pop where it eases in or out
			let near: Vec<i64> = (lo.max(t0 - 3)..=hi.min(t_last + 3)).collect();
			let now_frames: Vec<Rc<Frame>> = near.iter().map(|f| at(out, *f)).collect();
			let was_frames: Vec<Rc<Frame>> = near.iter().map(|f| if *f >= t0 && *f <= t_last { was(*f) } else { at(out, *f) }).collect();
			let popped = pops_in(engine, out, &now_frames, &limits) > pops_in(engine, out, &was_frames, &limits) + 1e-4;
			let legs_held = touched.iter().enumerate().all(|(i, f)| {
				let d = at(out, *f).diag.clone();
				leg_ok(&d, &before[i].diag) && other_ok(out, &d, &before[i].diag) && depths[i] <= depth_before[i] + SLACK
			});
			let now_get = |f: i64| at(out, f);
			let worst0 = worst_of(out, engine, &was);
			let worst1 = worst_of(out, engine, &now_get);
			let (sum_now, sum_was) = (sum_of(&now_get), sum_of(&was));
			if !legs_held || popped || !(sum_now < sum_was - 1e-6) || !(worst1 < worst0 - GOOD / 2.0) {
				for f in &touched {
					unset(out, *f);
				}
				for (i, f) in touched.iter().enumerate() {
					out.frames[(f - f0) as usize] = before[i].clone();
				}
				continue;
			}
			for f in &touched {
				let w = weight_at(out, *f);
				added_pitch[*f as usize] += lean * best.t * w;
				added_move[*f as usize] += SHIFT * best.t * w;
			}
			report.push(obj(vec![
				("side", s(k)),
				("frames", Value::Arr(vec![n(a as f64), n(b as f64)])),
				("lean", n(round4(lean * best.t))),
				("shift", Value::Arr(vec![n(round4(hd[0] * SHIFT * best.t)), n(round4(hd[2] * SHIFT * best.t))])),
				("drop", n(round4(drop * best.t))),
				("miss", Value::Arr(vec![n(round4(worst0)), n(round4(worst1))])),
			]));
		}
	}
	// a channel this fix made for a move it undid goes again
	if report.is_empty() {
		for ch in made {
			out.baked.remove(ch);
		}
		return None;
	}
	Some(obj(vec![
		("runs", Value::Arr(report)),
		("how", s("an out-of-reach hand on a pinned target: the body leaned (spine_pitch deg), shifted its hips (x, z m) and lowered them (m) toward it, eased in and out; the feet kept their targets")),
	]))
}
