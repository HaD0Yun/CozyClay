//! qa/hints-knee.js. The knee's stop in QA hints (compiler/limbs.js KNEE_FOLD, KNEE_STOP). An ankle target nearer the
//! hip than the knee folds leaves the ankle farther out: under the hip in a squat, down into the floor. So REACH
//! leg_miss, GROUND on that foot and KNEE (folds past the stop) say the same thing: the hips are lower than the legs
//! fold, bring the root up off the feet (a target above the hip: the foot out from it).
use super::seam_b::{cm, ix, m3s, ns, vec, Explain, Fix, Hint, Out, V3};
use crate::math as jm;

/// What the solver says of a knee on its stop: ` (the knee would fold 168deg; it bends to 150deg and stops at 160deg)`.
pub fn knee_why(out: &dyn Out, lead: &str, asked: f64) -> String {
	format!(" ({}the knee would fold {}deg; it bends to {}deg and stops at {}deg)", lead, ns(jm::round(asked)), ns(out.knee_fold()), ns(out.knee_stop()))
}

/// Hint for leg k at frame f whose ankle point T (the foot_k target, or the drawn ankle) is nearer the hip than the
/// knee folds KNEE_FOLD: the root up by what puts T at that fold's reach when T is under the hip, else foot_k out from
/// the hip by that much. `why` says why (kneeWhy).
pub fn knee_fold_hint(x: &dyn Explain, k: &str, f: i64, why: &str, t: V3) -> Hint {
	let side = if k == "l" { "Left" } else { "Right" };
	let sk = x.sk();
	let p = &x.fr(f).s.p;
	let (h, kn, a) = (p[ix(sk, &format!("{}UpLeg", side))], p[ix(sk, &format!("{}Leg", side))], p[ix(sk, &format!("{}Foot", side))]);
	let out = x.out();
	let v = cm::sub(t, h);
	let r = out.reach_at(cm::dist(h, kn), cm::dist(kn, a), out.knee_fold()) + 0.002;
	let outv = cm::scale(cm::norm(v), jm::max(0.0, r - cm::len(v)));
	// the hips up by d leave the target R from the hip: |v - d up| = R, the root above the target
	let d = v[1] + jm::sqrt(jm::max(0.0, v[1] * v[1] - cm::dot(v, v) + r * r));
	if v[1] < 0.0 {
		return Hint {
			cause: x.cause("root", f),
			hint: format!("root: raise {} m at f{}{}, or key foot_{} farther from the hip (wider or more forward)", m3s(d), f, why, k),
			fix: Some(Fix::delta("root", f as f64, [0.0, d, 0.0])),
		};
	}
	Hint {
		cause: x.cause(&format!("foot_{}", k), f),
		hint: format!("foot_{}: move {} m out from the hip at f{}{}, or raise root {} m", k, vec(&outv), f, why, m3s(d)),
		fix: Some(Fix::delta(&format!("foot_{}", k), f as f64, outv)),
	}
}
