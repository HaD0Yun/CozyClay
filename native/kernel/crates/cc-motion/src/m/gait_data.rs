//! engine-simple/gait-data.js (79 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion gait_data` against the module's traces
//! (each adapter below runs its function on a trace sample).
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::trace::{Adapter, Call};
use crate::types::*;

use super::gait::jv;

// ---- the module's exported values, as the JS has them at load ----
pub const RUN_HIPS: f64 = 0.955;
/// The JS value as JSON (an object or list of objects): parse it, or type it, in this module's port.
pub const WALK_CURVES_JSON: &str = r#"{"side":[-0.0003,[-0.0025,0.0249],[0.0002,0.0003],[-0.0005,0.0007]],"surge":[-0.0031,[-0.0056,-0.0046],[-0.0032,0.0136],[-0.0012,-0.0033]],"height":[1.0379,[0.0013,-0.0031],[-0.0118,0.0055],[-0.0004,-0.0002]],"pelvisYaw":[0.6494,[4.2147,0.9198],[0.4443,0.3141],[-0.1171,0.0189]],"pelvisList":[0.5413,[-3.4492,4.0181],[-0.0948,0.1646],[-0.5466,0.6193]],"chestYaw":[0.2542,[-4.4084,2.0776],[0.2769,0.3588],[0.0301,-0.4608]],"chestList":[2.9496,[-1.7391,0.1268],[0.0102,0.1938],[0.0127,-0.2852]],"wristX":[0.2548,[-0.0238,0.0085],[-0.0053,-0.0042],[-0.0011,0.0007]],"wristY":[-0.1688,[-0.0292,0.0055],[0.0106,-0.0065],[0.0001,0.0005]],"wristZ":[0.0473,[-0.1214,0.0286],[-0.0001,-0.0153],[-0.001,-0.0007]]}"#;
pub const WALK_SPEED: f64 = 1.2;
pub const WALK_WRIST: V3 = [0.27, -0.036, 0.039];

/// A curve: [its mean, then [cos, sin] for 1, 2 and 3 waves per cycle].
pub type Curve = (f64, [[f64; 2]; 3]);

/// WALK_CURVES, by name.
pub fn walk_curve(name: &str) -> Option<Curve> {
	Some(match name {
		"side" => (-0.0003, [[-0.0025, 0.0249], [0.0002, 0.0003], [-0.0005, 0.0007]]),
		"surge" => (-0.0031, [[-0.0056, -0.0046], [-0.0032, 0.0136], [-0.0012, -0.0033]]),
		"height" => (1.0379, [[0.0013, -0.0031], [-0.0118, 0.0055], [-0.0004, -0.0002]]),
		"pelvisYaw" => (0.6494, [[4.2147, 0.9198], [0.4443, 0.3141], [-0.1171, 0.0189]]),
		"pelvisList" => (0.5413, [[-3.4492, 4.0181], [-0.0948, 0.1646], [-0.5466, 0.6193]]),
		"chestYaw" => (0.2542, [[-4.4084, 2.0776], [0.2769, 0.3588], [0.0301, -0.4608]]),
		"chestList" => (2.9496, [[-1.7391, 0.1268], [0.0102, 0.1938], [0.0127, -0.2852]]),
		"wristX" => (0.2548, [[-0.0238, 0.0085], [-0.0053, -0.0042], [-0.0011, 0.0007]]),
		"wristY" => (-0.1688, [[-0.0292, 0.0055], [0.0106, -0.0065], [0.0001, 0.0005]]),
		"wristZ" => (0.0473, [[-0.1214, 0.0286], [-0.0001, -0.0153], [-0.001, -0.0007]]),
		_ => return None,
	})
}

/// `curve(c, ph)`: a curve at phase ph, about its mean.
pub fn curve_of(c: &Curve, ph: f64) -> f64 {
	let mut n = 0.0;
	for (i, [a, b]) in c.1.iter().enumerate() {
		let w = 2.0 * PI * (i as f64 + 1.0) * ph;
		n = n + a * cos(w) + b * sin(w);
	}
	n
}

/// `curve(c, ph)` on the JS value (a curve as an array).
pub fn curve(c: &JsVal, ph: f64) -> Res<f64> {
	let items = jv::list(c);
	let mut n = 0.0;
	for (i, ab) in items.iter().skip(1).enumerate() {
		let (a, b) = (jv::f(ab, 0), jv::f(ab, 1));
		let w = 2.0 * PI * (i as f64 + 1.0) * ph;
		n = n + a * cos(w) + b * sin(w);
	}
	Ok(n)
}

const RUN_RATE: [f64; 2] = [125.9, 11.31];
const WALK_ANKLE_TOP: f64 = 0.188;
const RUN_V: [f64; 3] = [1.96, 2.94, 4.05];

/// A run curve at one captured speed: a number or a curve.
#[derive(Clone, Copy)]
enum RunC {
	N(f64),
	C(Curve),
}

fn run_curves(n: &str) -> Option<[RunC; 3]> {
	use RunC::*;
	let c = |m: f64, a: [f64; 2], b: [f64; 2], d: [f64; 2]| C((m, [a, b, d]));
	Some(match n {
		"stance" => [N(0.496), N(0.325), N(0.287)],
		"ankleTop" => [N(0.225), N(0.311), N(0.405)],
		"leanUp" => [N(3.0), N(4.1), N(5.3)],
		"side" => [c(0.0022, [-0.0048, -0.0017], [0.0, 0.0], [0.0, 0.0003]), c(-0.014, [0.0136, -0.0024], [0.0, 0.0], [0.0004, 0.0002]), c(0.0036, [-0.0047, 0.0036], [0.0, 0.0], [-0.0025, 0.0004])],
		"surge" => [c(-0.0087, [0.0, 0.0], [0.0129, 0.0024], [0.0, 0.0]), c(-0.027, [0.0, 0.0], [0.0185, -0.0073], [0.0, 0.0]), c(-0.0107, [0.0, 0.0], [0.0105, -0.0135], [0.0, 0.0])],
		"height" => [c(1.0322, [0.0, 0.0], [0.0372, -0.0323], [0.0, 0.0]), c(1.0368, [0.0, 0.0], [0.0107, -0.0419], [0.0, 0.0]), c(1.0259, [0.0, 0.0], [-0.0055, -0.0382], [0.0, 0.0])],
		"pelvisYaw" => [c(1.0479, [-1.0364, -0.5267], [0.0, 0.0], [-0.2612, 0.5432]), c(2.2031, [-3.7613, 0.3035], [0.0, 0.0], [1.3214, 1.4565]), c(-1.8886, [-3.8658, -3.8537], [0.0, 0.0], [-0.0394, -0.6195])],
		"pelvisList" => [c(-1.7276, [0.4209, -0.0855], [0.0, 0.0], [-1.7907, -0.4211]), c(-0.8084, [-2.9074, 3.1218], [0.0, 0.0], [-1.4596, 0.8379]), c(0.1213, [-1.1735, 5.2389], [0.0, 0.0], [-0.6451, 2.064])],
		"chestYaw" => [c(3.3314, [-11.7797, 6.7596], [0.0, 0.0], [0.4573, 0.1132]), c(2.3711, [-9.0526, 5.1639], [0.0, 0.0], [0.8463, 0.4318]), c(0.2935, [-10.5052, 7.2411], [0.0, 0.0], [0.4748, -0.7681])],
		"chestList" => [c(-0.5497, [-0.086, -5.0957], [0.0, 0.0], [0.7988, 0.0498]), c(2.4045, [-1.2203, -1.8937], [0.0, 0.0], [0.2597, -0.0195]), c(0.9457, [-1.7749, -0.6644], [0.0, 0.0], [0.1505, -0.3168])],
		"wristX" => [c(0.1779, [0.0247, -0.0056], [-0.0069, 0.0012], [0.0045, 0.0028]), c(0.2064, [0.0357, -0.0236], [-0.0036, 0.0129], [0.0045, 0.0035]), c(0.1895, [0.0338, -0.0479], [0.0023, 0.0118], [0.0062, -0.0024])],
		"wristY" => [c(0.2996, [-0.0526, 0.0167], [0.0373, -0.032], [0.0034, 0.0022]), c(0.1121, [-0.0244, 0.0393], [0.004, -0.025], [-0.0013, -0.0014]), c(0.1676, [-0.0142, 0.0498], [-0.0201, -0.0564], [0.0008, -0.0044])],
		"wristZ" => [c(0.1544, [-0.0861, 0.064], [-0.0118, -0.0029], [0.0038, -0.0059]), c(0.0393, [-0.1112, 0.1116], [-0.0141, 0.0201], [-0.0013, -0.0007]), c(0.0967, [-0.0851, 0.1379], [-0.0079, 0.0328], [-0.0084, 0.0031])],
		"lean" => [c(-1.1154, [0.0, 0.0], [-0.5553, -0.3312], [0.0, 0.0]), c(0.9945, [0.0, 0.0], [-1.1279, 1.6782], [0.0, 0.0]), c(7.1577, [0.0, 0.0], [-0.4225, 2.3995], [0.0, 0.0])],
		_ => return None,
	})
}

/// A runner's step at v m/s.
fn run_step(v: f64) -> f64 {
	max(0.05, v) * 60.0 / (RUN_RATE[0] + RUN_RATE[1] * max(0.0, v))
}

/// `runCurve(n, v, ph = null)` (ph None: the mean). A name with no curve: the JS throws (undefined[i]).
pub fn run_curve_at(n: &str, v: f64, ph: Option<f64>) -> Res<f64> {
	let Some(rows) = run_curves(n) else { return Err(Thrown::Other(format!("RUN_CURVES has no {n}"))) };
	let found = RUN_V.iter().rposition(|s| *s <= v).map(|i| i as f64).unwrap_or(-1.0);
	let i = clamp(found, 0.0, (RUN_V.len() - 2) as f64) as usize;
	let t = clamp01((v - RUN_V[i]) / (RUN_V[i + 1] - RUN_V[i]));
	let at = |c: &RunC| match c {
		RunC::N(x) => *x,
		RunC::C(c) => match ph {
			None => c.0,
			Some(p) => curve_of(c, p),
		},
	};
	Ok(mix(at(&rows[i]), at(&rows[i + 1]), t))
}

/// `runCurve(n, v, ph)` as the JS is called.
pub fn run_curve(n: &String, v: f64, ph: f64) -> Res<f64> {
	run_curve_at(n, v, if ph.is_nan() { None } else { Some(ph) })
}

/// `runAt(v, walk, run, base)`, on the gait tables as ordered maps of numbers.
pub fn run_at_t(v: f64, walk: &Obj<f64>, run: &Obj<f64>, base: f64) -> Obj<f64> {
	let top = RUN_V[2];
	let rate = RUN_RATE[0] + RUN_RATE[1] * max(0.0, v);
	let stance = min(0.5, run_curve_at("stance", v, None).unwrap_or(f64::NAN) * min(1.0, run_step(top) / run_step(v)));
	let mut o = Obj(run.0.clone());
	o.set("stepFrames", 1440.0 / rate);
	o.set("sw", 2.0 * (1.0 - stance));
	o.set("step", max(0.05, v) * 60.0 / rate);
	o.set("maxStride", run_step(RUN_V[2]));
	o.set("swLong", 2.0 * (1.0 - run_curve_at("stance", RUN_V[2], None).unwrap_or(f64::NAN)));
	o.set("base", base);
	o.set("lean", walk.get("lean").copied().unwrap_or(f64::NAN) + rad(run_curve_at("leanUp", v, None).unwrap_or(f64::NAN)));
	o.set("lift", walk.get("lift").copied().unwrap_or(f64::NAN) + run_curve_at("ankleTop", v, None).unwrap_or(f64::NAN) - WALK_ANKLE_TOP);
	o
}

/// `runAt(v, walk, run, base)` on JS values.
pub fn run_at(v: f64, walk: &JsVal, run: &JsVal, base: f64) -> Res<JsVal> {
	let w: Obj<f64> = crate::js::FromJs::from_js(walk);
	let r: Obj<f64> = crate::js::FromJs::from_js(run);
	Ok(crate::js::ToJs::to_js(&run_at_t(v, &w, &r, base)))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("curve", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let ph: f64 = call.arg(1);
			call.done(curve(&c, ph))
		}),
		("runAt", |call: &mut Call| {
			let v: f64 = call.arg(0);
			let walk: JsVal = call.arg(1);
			let run: JsVal = call.arg(2);
			let base: f64 = call.arg(3);
			call.done(run_at(v, &walk, &run, base))
		}),
		("runCurve", |call: &mut Call| {
			let n: String = call.arg(0);
			let v: f64 = call.arg(1);
			let ph = call.args.get(2).and_then(|x| x.num());
			call.done(run_curve_at(&n, v, ph))
		}),
	]
}
