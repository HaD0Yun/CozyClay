//! engine-simple/legs-told.js (33 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion legs_told` against the module's traces
//! (each adapter below runs its function on a trace sample). The clip is the parsed clip, a JS value.
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::rig::{j, rig};
use crate::trace::{Adapter, Call};
use crate::types::*;

use super::air_told::{joint_p, joint_q, js_str};
use super::gait::jv;

const KNEE_AT: f64 = 0.1;
const OFF: f64 = 0.03;
const KNEE: [usize; 2] = [j::LEFT_LEG, j::RIGHT_LEG];
const ANKLE: [usize; 2] = [j::LEFT_FOOT, j::RIGHT_FOOT];
const NAME: [&str; 2] = ["left", "right"];

/// `legLines(clip, aux)` on the legs of aux.
pub fn leg_lines_t(clip: &JsVal, legs: &[JsVal]) -> Res<Vec<String>> {
	let r = rig();
	let toe_v = sub(r.tip("LeftFoot"), r.rest[j::LEFT_FOOT]);
	let mut out: Vec<String> = Vec::new();
	for e in legs {
		let verb = e.get("verb");
		let feet = e.get("feet");
		if verb.str() != Some("kneel") && !jv::truthy(feet) {
			continue;
		}
		let c = jv::list(clip.get("characters")).iter().find(|x| x.get("id") == e.get("who")).cloned().ok_or_else(|| Thrown::Other("legLines: no character of that id".into()))?;
		let s = jv::opt_num(c.get("scale")).unwrap_or(1.0);
		let ff = jv::num(clip.get("frameCount"));
		let p = |f: f64, jn: usize| joint_p(&c, f, jn);
		let toe = |f: f64, jn: usize| {
			let d = q_rotate(joint_q(&c, f, jn), toe_v);
			let pp = p(f, jn);
			[pp[0] + d[0] * s, pp[1] + d[1] * s, pp[2] + d[2] * s]
		};
		let (ef, ef1) = (jv::num(e.get("f")), jv::num(e.get("f1")));
		let f1 = min(ff - 1.0, ef1);
		let low = |f: f64, i: usize| min(toe(f, ANKLE[i])[1], p(f, ANKLE[i])[1] - r.ankle_height * s);
		let mut parts: Vec<String> = Vec::new();
		if verb.str() == Some("kneel") && ef1 > ef {
			for i in 0..2 {
				let mut at: Option<f64> = None;
				let mut f = ef;
				while f <= f1 && at.is_none() {
					if p(f, KNEE[i])[1] - low(f, i) < KNEE_AT * s {
						at = Some(f);
					}
					f += 1.0;
				}
				parts.push(match at {
					None => format!("{} knee not at the floor by f{}", NAME[i], num_str(f1)),
					Some(a) => format!("{} knee at the floor from f{}", NAME[i], num_str(a)),
				});
			}
		}
		if let JsVal::Obj(fields) = feet {
			for (k, g) in fields.iter() {
				if *g == JsVal::Undef {
					continue;
				}
				let side = match k.as_str() {
					"L" => 0,
					"R" => 1,
					_ => return Err(Thrown::Other(format!("legLines: no foot {k}"))),
				};
				let jn = ANKLE[side];
				let fw = q_rotate(joint_q(&c, f1, jn), [0.0, 0.0, 1.0]);
				let l0 = hypot2(fw[0], fw[2]);
				let l = if l0 != 0.0 && !l0.is_nan() { l0 } else { 1.0 };
				let t = toe(f1, jn);
				let at = if e.get("on").is_nullish() { [t[0] - fw[0] / l * toe_v[2] * s, t[2] - fw[2] / l * toe_v[2] * s] } else { jv::v2(e.get("set").get(k)) };
				let d = hypot2(at[0] - jv::f(g, 0), at[1] - jv::f(g, 1));
				if d > OFF * s {
					parts.push(format!("{} foot {} mm from where feet set it", NAME[side], num_str(round(d * 1000.0))));
				}
			}
		}
		if jv::truthy(e.get("cut")) {
			parts.push("its steps and change want more frames than its action has: played faster, in those".to_string());
		}
		if !parts.is_empty() {
			let lead = e.get("lead");
			let lag = e.get("lag");
			let leads = if lead.is_nullish() { String::new() } else { format!(" ({} leg leads, the other {} frame{} later)", NAME.get(jv::num(lead) as usize).copied().unwrap_or("undefined"), js_str(lag), if *lag == JsVal::Num(1.0) { "" } else { "s" }) };
			out.push(format!("- {} {} f{}-{}{}: {}", js_str(e.get("who")), js_str(verb), js_str(e.get("f")), js_str(e.get("f1")), leads, parts.join("; ")));
		}
	}
	if out.is_empty() {
		return Ok(out);
	}
	let mut all = vec!["legs (each kneel and each change with feet, from the clip; a knee is at the floor under 0.1 m, times the body's scale, over its foot's lowest point):".to_string()];
	all.extend(out);
	Ok(all)
}

/// `legLines(clip, aux)`.
pub fn leg_lines(clip: &JsVal, aux: &Aux) -> Res<Vec<String>> {
	leg_lines_t(clip, aux.legs.as_deref().unwrap_or(&[]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("legLines", |call: &mut Call| {
		let clip: JsVal = call.arg(0);
		let aux: JsVal = call.arg(1);
		let legs = jv::list(aux.get("legs")).to_vec();
		call.done(leg_lines_t(&clip, &legs))
	})]
}
