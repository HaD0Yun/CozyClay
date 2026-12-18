//! src/motion3/compiler/auto.js: the walk's automatic rules outside the walk (#1080) and the gaze toward a target
//! (#1081), on the baked channels before the frames are solved. spec.auto: undefined = all on, false = all off,
//! { knee, foot, arms, look } each true | false. A rule fills only a channel nobody keys.
//!   foot  a planted foot keeps the heading it landed with; between plants it turns to its next landing's heading
//!   knee  the knee points over its foot
//!   arms  an arm free for the whole take swings against its own leg while the hips travel
//!   look  spec.look [{ f, at }]: head_yaw and head_pitch turn the head to it, eased over TURN frames between targets
use std::collections::HashMap;

use super::channels::{Baked, Key};
use super::compile::{truthy, v3_of, Out};
use super::math::{add, apply, clamp, ry, sub, V3};
use super::pose::{Ch, Res};
use crate::js::JsVal;
use crate::math as jm;

const PLANT: f64 = 0.25;
const STEP: f64 = 0.05;
const LIFT: f64 = 0.03;
const SWING_GAIN: f64 = 55.0;
const SWING_MAX: f64 = 22.0;
const TRAVEL: f64 = 0.15;
const TURN: f64 = 8.0;
/// x * x * (3 - 2 x), no clamp.
pub fn smooth(x: f64) -> f64 {
	x * x * (3.0 - 2.0 * x)
}
fn deg(r: f64) -> f64 {
	(r * 180.0) / jm::PI
}
fn wrap(a: f64) -> f64 {
	a - 360.0 * jm::round(a / 360.0)
}

struct AutoOpts {
	knee: bool,
	foot: bool,
	arms: bool,
	look: bool,
}
fn auto_options(auto: &JsVal) -> AutoOpts {
	if matches!(auto, JsVal::Bool(false)) {
		return AutoOpts { knee: false, foot: false, arms: false, look: false };
	}
	let on = |k: &str| match auto {
		JsVal::Obj(_) => !matches!(auto.get(k), JsVal::Bool(false)),
		_ => true,
	};
	AutoOpts { knee: on("knee"), foot: on("foot"), arms: on("arms"), look: on("look") }
}

/// Per channel, the frames its keys own: [first, last] key frame.
fn spans(keys: &[Key]) -> HashMap<String, (f64, f64)> {
	let mut s: HashMap<String, (f64, f64)> = HashMap::new();
	for k in keys {
		for (ch, _) in &k.set.0 {
			let (a, b) = s.get(ch).copied().unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
			s.insert(ch.clone(), (jm::min(a, k.f), jm::max(b, k.f)));
		}
	}
	s
}

/// Sets channel ch to the rule's values when nobody keys it.
fn fill(baked: &mut Baked, ch: &str, span: Option<&(f64, f64)>, values: Vec<Ch>) {
	if span.is_none() {
		baked.set(ch, values);
	}
}

/// Planted frames of one foot from its baked ankle target.
fn foot_runs(foot: &[V3], fps: f64, ground_y: f64) -> Vec<bool> {
	let n = foot.len();
	let lim = PLANT / fps;
	(0..n)
		.map(|f| {
			let lo = f.saturating_sub(1);
			let hi = (f + 1).min(n - 1);
			let (a, b) = (foot[lo], foot[hi]);
			let v = jm::hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]) / jm::max(1.0, (hi - lo) as f64);
			v < lim && foot[f][1] < ground_y + 0.04
		})
		.collect()
}

/// spec.look's target point at frame f (None: none).
fn look_point(out: &Out, at: &JsVal, f: f64) -> Res<Option<V3>> {
	if let JsVal::Arr(_) = at {
		return Ok(v3_of(at));
	}
	let Some(text) = at.str() else { return Ok(None) };
	let (kind, id) = match text.find(':') {
		Some(i) => (&text[..i], &text[i + 1..]),
		None => (text, ""),
	};
	let object_pos = |oid: &str| -> Res<Option<V3>> {
		let from_tracks = out.objects_at(f)?.map(|b| b.get(oid).clone()).unwrap_or(JsVal::Undef);
		let bx = if from_tracks.is_nullish() { out.ctx.scene.get("objects").get(oid).clone() } else { from_tracks };
		if !truthy(bx.get("pos")) {
			return Ok(None);
		}
		let p = if bx.get("center").is_nullish() { bx.get("pos") } else { bx.get("center") };
		Ok(v3_of(p))
	};
	match kind {
		"object" => object_pos(id),
		"anchor" => {
			let a = out.ctx.spec.get("anchors").get(id);
			if a.get("kind").str() == Some("world") {
				if let JsVal::Arr(_) = a.get("p") {
					return Ok(v3_of(a.get("p")));
				}
			}
			if truthy(a.get("object")) {
				return object_pos(&super::overlap::prop_key(a.get("object")));
			}
			Ok(None)
		}
		_ => Ok(None),
	}
}

/// /^((armw|hand|elbow|aswing|abend|wtwist|wflex)_<k>|w_.+_<k>)$/
fn arm_keyed(ch: &str, k: &str) -> bool {
	let Some(base) = ch.strip_suffix(&format!("_{k}")) else { return false };
	matches!(base, "armw" | "hand" | "elbow" | "aswing" | "abend" | "wtwist" | "wflex") || (base.starts_with("w_") && base.len() > 2)
}

/// Fills the automatic channels into out.baked (compile.rs rebake, after the head's own layers) -> the report or None.
pub fn auto_layer(out: &Out) -> Res<Option<JsVal>> {
	let ctx = &out.ctx;
	let spec = &ctx.spec;
	let sk = &ctx.sk;
	let mut baked: Baked = (**out.baked.borrow()).clone();
	let n = out.frame_count;
	let fps = out.fps;
	let opt = auto_options(spec.get("auto"));
	let own = spans(&out.keys.borrow());
	let mut report: Vec<(String, JsVal)> = Vec::new();
	let yaws = baked.nums("yaw");
	let yaw_at = |f: usize| yaws.as_ref().and_then(|y| y.get(f).copied()).unwrap_or(0.0);
	let ground_y = sk.rest_world_pos[sk.i("LeftFoot")][1];
	let feet_of = |b: &Baked, k: &str| -> Option<Vec<V3>> { b.get(&format!("foot_{k}")).map(|v| v.iter().map(|x| x.as_v3().unwrap_or([f64::NAN; 3])).collect()) };
	let feet = [feet_of(&baked, "l"), feet_of(&baked, "r")];
	if opt.foot {
		for (si, k) in ["l", "r"].iter().enumerate() {
			let Some(foot) = &feet[si] else { continue };
			let planted = foot_runs(foot, fps, ground_y);
			let mut yaw = vec![f64::NAN; n];
			let mut f = 0;
			let mut held = yaw_at(0);
			while f < n {
				if planted[f] {
					held = yaw_at(f);
					while f < n && planted[f] {
						yaw[f] = held;
						f += 1;
					}
					continue;
				}
				let a = f;
				while f < n && !planted[f] {
					f += 1;
				}
				let b = f - 1;
				let land = if f < n { yaw_at(f) } else { yaw_at(n - 1) };
				let from = held;
				let d = wrap(land - from);
				let l = (b - a + 1) as f64;
				// a step lifts the foot (LIFT m) and travels STEP m; a foot slid along the floor keeps the body's heading
				let mut top: f64 = 0.0;
				for i in a..=b {
					top = jm::max(top, foot[i][1] - ground_y);
				}
				let step = top >= LIFT && jm::hypot2(foot[b][0] - foot[a][0], foot[b][2] - foot[a][2]) >= STEP;
				for i in a..=b {
					let u = ((i - a) as f64 + 0.5) / l;
					yaw[i] = if step { from + d * smooth(u) } else { yaw_at(i) };
				}
				held = if step { land } else { yaw_at(b) };
			}
			let ch = format!("fyaw_{k}");
			fill(&mut baked, &ch, own.get(&ch), yaw.into_iter().map(Ch::Num).collect());
			let count = planted.iter().filter(|x| !**x).count() as f64;
			match report.iter_mut().find(|(n, _)| n == "foot") {
				Some(slot) => slot.1 = JsVal::Num(slot.1.num().unwrap_or(0.0) + count),
				None => report.push(("foot".into(), JsVal::Num(count))),
			}
		}
	}
	if opt.knee {
		for (si, k) in ["l", "r"].iter().enumerate() {
			// only beside a foot heading the rule set: a keyed heading with an unkeyed knee is a pose the keys chose
			if feet[si].is_none() || own.contains_key(&format!("fyaw_{k}")) {
				continue;
			}
			let fy = baked.nums(&format!("fyaw_{k}"));
			let pole: Vec<Ch> = (0..n)
				.map(|f| {
					let h = fy.as_ref().map(|v| v[f]).unwrap_or_else(|| yaw_at(f));
					Ch::Vec(apply(&ry(clamp(wrap(h - yaw_at(f)), -70.0, 70.0)), [0.0, 0.0, 1.0]).to_vec())
				})
				.collect();
			let ch = format!("knee_{k}");
			fill(&mut baked, &ch, own.get(&ch), pole);
			if !report.iter().any(|(n, _)| n == "knee") {
				report.push(("knee".into(), JsVal::Bool(true)));
			}
		}
	}
	if opt.arms && baked.has("root") && feet[0].is_some() && feet[1].is_some() {
		let root: Vec<V3> = baked.get("root").unwrap().iter().map(|x| x.as_v3().unwrap_or([f64::NAN; 3])).collect();
		let speed: Vec<f64> = (0..n)
			.map(|f| {
				let lo = f.saturating_sub(1);
				let hi = (f + 1).min(n - 1);
				let (a, b) = (root[lo], root[hi]);
				jm::hypot2(b[0] - a[0], b[2] - a[2]) * fps / jm::max(1.0, (hi - lo) as f64)
			})
			.collect();
		for (si, k) in ["l", "r"].iter().enumerate() {
			// only an arm no key touches (IK, a target, a pole, its own swing or wrist)
			if ctx.busy.borrow()[si].is_some() || own.keys().any(|ch| arm_keyed(ch, k)) {
				continue;
			}
			let armw = baked.nums(&format!("armw_{k}"));
			let foot = feet[si].as_ref().unwrap();
			let mut swing = vec![0.0; n];
			let mut bend = vec![0.0; n];
			for f in 0..n {
				let free = 1.0 - jm::max(clamp(armw.as_ref().map(|a| a[f]).unwrap_or(0.0), 0.0, 1.0), 0.0);
				let travel = clamp((speed[f] - TRAVEL) / 0.5, 0.0, 1.0);
				let y = (yaw_at(f) * jm::PI) / 180.0;
				let fwd = [jm::sin(y), 0.0, jm::cos(y)];
				let d = (foot[f][0] - root[f][0]) * fwd[0] + (foot[f][2] - root[f][2]) * fwd[2];
				swing[f] = clamp(-SWING_GAIN * d, -SWING_MAX, SWING_MAX) * travel * free;
				bend[f] = (10.0 + 0.4 * jm::max(0.0, swing[f])) * travel * free;
			}
			// a moving average over 5 frames: the swing follows the legs without their contact jerks
			let avg = |a: &[f64]| -> Vec<Ch> {
				(0..n)
					.map(|f| {
						let (mut s, mut c) = (0.0, 0.0);
						for i in f as i64 - 2..=f as i64 + 2 {
							if i >= 0 && (i as usize) < n {
								s += a[i as usize];
								c += 1.0;
							}
						}
						Ch::Num(s / c)
					})
					.collect()
			};
			if swing.iter().any(|v| v.abs() > 0.5) {
				let (sc, bc) = (format!("aswing_{k}"), format!("abend_{k}"));
				fill(&mut baked, &sc, own.get(&sc), avg(&swing));
				fill(&mut baked, &bc, own.get(&bc), avg(&bend));
				if !report.iter().any(|(n, _)| n == "arms") {
					report.push(("arms".into(), JsVal::Bool(true)));
				}
			}
		}
	}
	let mut looks: Vec<(f64, JsVal)> = if opt.look {
		spec.get("look").arr().unwrap_or(&[]).iter().filter(|l| truthy(l) && l.get("f").num().is_some_and(|f| f.fract() == 0.0 && f.is_finite())).map(|l| (l.get("f").num().unwrap(), l.get("at").clone())).collect()
	} else {
		Vec::new()
	};
	looks.sort_by(|a, b| (a.0 - b.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	if !looks.is_empty() {
		// the tracks read the baked channels as auto leaves them: write them back before the looks read objects
		*out.baked.borrow_mut() = std::rc::Rc::new(baked.clone());
		let head = sk.i("Head");
		let hips = sk.i("Hips");
		let rel = sub(sk.rest_world_pos[head], sk.rest_world_pos[hips]);
		let kept_yaw = baked.nums("head_yaw").unwrap_or_else(|| vec![0.0; n]);
		let kept_pitch = baked.nums("head_pitch").unwrap_or_else(|| vec![0.0; n]);
		let spine_pitch = baked.nums("spine_pitch");
		let pitch = baked.nums("pitch");
		let roots = baked.get("root").cloned();
		let angles_at = |at: &JsVal, f: usize| -> Res<Option<[f64; 2]>> {
			let p = look_point(out, at, f as f64)?;
			let root = roots.as_ref().and_then(|r| r.get(f)).and_then(Ch::as_v3);
			let (Some(p), Some(root)) = (p, root) else { return Ok(None) };
			let h = add(root, apply(&ry(yaw_at(f)), rel));
			let dw = sub(p, h);
			let dl = apply(&ry(-yaw_at(f)), dw);
			let yaw = clamp(deg(jm::atan2(dl[0], dl[2])), -75.0, 75.0);
			let pt = clamp(deg(jm::atan2(-dl[1], jm::hypot2(dl[0], dl[2]))) - spine_pitch.as_ref().map(|v| v[f]).unwrap_or(0.0) - pitch.as_ref().map(|v| v[f]).unwrap_or(0.0), -45.0, 70.0);
			Ok(Some([yaw, pt]))
		};
		let target = |f: usize| -> JsVal {
			let mut at = JsVal::Undef;
			for (lf, la) in &looks {
				if *lf <= f as f64 {
					at = la.clone();
				}
			}
			at
		};
		let mut hy = vec![0.0; n];
		let mut hp = vec![0.0; n];
		let mut last_switch = f64::NEG_INFINITY;
		let mut from: Option<[f64; 2]> = None;
		for f in 0..n {
			let at = target(f);
			let sw = looks.iter().any(|(lf, _)| *lf == f as f64);
			if sw && f > 0 {
				last_switch = f as f64;
				from = Some([hy[f - 1], hp[f - 1]]);
			}
			let want = if at.is_nullish() { None } else { angles_at(&at, f)? };
			let base = want.unwrap_or([kept_yaw[f], kept_pitch[f]]);
			let u = if from.is_some() { smooth(jm::min(1.0, (f as f64 - last_switch) / TURN)) } else { 1.0 };
			match from {
				Some(fr) => {
					hy[f] = fr[0] + (base[0] - fr[0]) * u;
					hp[f] = fr[1] + (base[1] - fr[1]) * u;
				}
				None => {
					hy[f] = base[0];
					hp[f] = base[1];
				}
			}
		}
		baked.set_nums("head_yaw", hy);
		baked.set_nums("head_pitch", hp);
		report.push(("look".into(), JsVal::Num(looks.len() as f64)));
	}
	*out.baked.borrow_mut() = std::rc::Rc::new(baked);
	Ok(if report.is_empty() { None } else { Some(JsVal::object(report)) })
}
