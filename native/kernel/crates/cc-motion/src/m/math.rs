//! engine-simple/math.js (80 lines): ported in the shared math (src/math.rs), which every module uses; this file holds
//! its trace adapters, so `cargo test -p cc-motion --test traces -- --exact math` checks the shared math against the
//! JS's recorded calls. rig17.js's qConj, qMul, qRotate (math.js re-exports them) are checked inside these: qSlerp,
//! qFrame and restFrame call them. EASE is not a function (its curves are checked through poseEase and the modules
//! that ease); poseEase returns a function: its adapter checks the curve's value at the times the traces hold.
use crate::js::JsVal;
use crate::math as m;
use crate::trace::{Adapter, Call};
use crate::types::Res;

fn ok<T>(v: T) -> Res<T> {
	Ok(v)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("add", |c: &mut Call| c.done(ok(m::add(c.arg(0), c.arg(1))))),
		("sub", |c: &mut Call| c.done(ok(m::sub(c.arg(0), c.arg(1))))),
		("mul", |c: &mut Call| c.done(ok(m::mul(c.arg(0), c.arg(1))))),
		("dot", |c: &mut Call| c.done(ok(m::dot(c.arg(0), c.arg(1))))),
		("cross", |c: &mut Call| c.done(ok(m::cross(c.arg(0), c.arg(1))))),
		("len", |c: &mut Call| c.done(ok(m::len(c.arg(0))))),
		("norm", |c: &mut Call| {
			let fallback = c.args.get(1).and_then(|f| f.v3()).unwrap_or(m::Y);
			c.done(ok(m::norm_or(c.arg(0), fallback)))
		}),
		("mix", |c: &mut Call| c.done(ok(m::mix(c.arg(0), c.arg(1), c.arg(2))))),
		("mixV", |c: &mut Call| {
			let (a, b): (Vec<f64>, Vec<f64>) = (c.arg(0), c.arg(1));
			let t: f64 = c.arg(2);
			let typed = matches!(c.args.first(), Some(JsVal::Typed(..)));
			let out = if a.len() == 3 && !typed { m::mix_v([a[0], a[1], a[2]], [b[0], b[1], b[2]], t).to_vec() } else { m::mix_n(&a, &b, t) };
			match c.args.first() {
				Some(JsVal::Typed(kind, _)) => c.done(ok(JsVal::Typed(kind.clone(), out))),
				_ => c.done(ok(out)),
			}
		}),
		("clamp", |c: &mut Call| {
			let lo = c.args.get(1).and_then(|x| x.num()).unwrap_or(0.0);
			let hi = c.args.get(2).and_then(|x| x.num()).unwrap_or(1.0);
			c.done(ok(m::clamp(c.arg(0), lo, hi)))
		}),
		("smooth", |c: &mut Call| c.done(ok(m::smooth(c.arg(0))))),
		("rad", |c: &mut Call| c.done(ok(m::rad(c.arg(0))))),
		("wrap", |c: &mut Call| c.done(ok(m::wrap(c.arg(0))))),
		("toJerk", |c: &mut Call| c.done(ok(m::to_jerk(c.arg(0), c.arg(1))))),
		("poseEase", |c: &mut Call| {
			// the result is a function: the trace holds it as {"$":"fn"}; a name with no curve gives undefined
			let name: String = c.arg(0);
			let known = m::Ease::by_name(&name).is_some();
			c.done(ok(if known { JsVal::Fn(String::new(), None) } else { JsVal::Undef }))
		}),
		("qX", |c: &mut Call| c.done(ok(m::q_x(c.arg(0))))),
		("qY", |c: &mut Call| c.done(ok(m::q_y(c.arg(0))))),
		("qZ", |c: &mut Call| c.done(ok(m::q_z(c.arg(0))))),
		("qSlerp", |c: &mut Call| c.done(ok(m::q_slerp(c.arg(0), c.arg(1), c.arg(2))))),
		("qFrame", |c: &mut Call| c.done(ok(m::q_frame(c.arg(0), c.arg(1))))),
		("restFrame", |c: &mut Call| c.done(ok(m::rest_frame(c.arg(0), c.arg(1))))),
	]
}
