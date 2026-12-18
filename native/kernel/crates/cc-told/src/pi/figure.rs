//! src/lowvis/pi/figure.mjs (51 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_figure
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): FIGURE_PARTS.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use cc_motion::math::{hypot, Q, V3};
use cc_motion::rig::rig;
use std::sync::OnceLock;

/// One box of the box look's figure: its joint, centre relative to the joint at rest, size in its own frame, rest
/// rotation, accent colour, on the figure's right side.
#[derive(Clone, Debug)]
pub struct Part {
	pub joint: usize,
	pub off: V3,
	pub size: V3,
	pub q: Q,
	pub dark: bool,
	pub right: bool,
}
const GAP: f64 = 0.012;
fn jr(name: &str) -> V3 {
	let r = rig();
	r.rest[r.index(name).unwrap()]
}
fn ix(name: &str) -> usize {
	rig().index(name).unwrap()
}
fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// The rotation that turns +Y onto the unit vector d.
fn from_y(d: V3) -> Q {
	let q = [d[2], 0.0, -d[0], 1.0 + d[1]];
	let l = hypot(&q);
	if l < 1e-9 {
		[1.0, 0.0, 0.0, 0.0]
	} else {
		q.map(|v| v / l)
	}
}
/// FIGURE_PARTS: every box of the figure, in rest space relative to its joint.
pub fn figure_parts() -> &'static Vec<Part> {
	static P: OnceLock<Vec<Part>> = OnceLock::new();
	P.get_or_init(|| {
		let mut parts: Vec<Part> = Vec::new();
		let block = |parts: &mut Vec<Part>, joint: &str, centre: V3, size: V3, dark: bool, right: bool| parts.push(Part { joint: ix(joint), off: sub(centre, jr(joint)), size, q: [0.0, 0.0, 0.0, 1.0], dark, right });
		let limb = |parts: &mut Vec<Part>, joint: &str, from: V3, to: V3, w: f64, d: f64, right: bool| {
			let v = sub(to, from);
			let length = hypot(&v);
			let mid = [0, 1, 2].map(|k| (from[k] + to[k]) / 2.0);
			parts.push(Part { joint: ix(joint), off: sub(mid, jr(joint)), size: [w, length - GAP * 2.0, d], q: from_y(v.map(|a| a / length)), dark: false, right });
		};
		block(&mut parts, "Hips", [0.0, 1.045, 0.005], [0.3, 0.185, 0.19], false, false);
		block(&mut parts, "Spine", [0.0, 1.238, 0.0], [0.245, 0.17, 0.16], false, false);
		block(&mut parts, "Spine2", [0.0, 1.42, -0.025], [0.31, 0.165, 0.2], false, false);
		block(&mut parts, "Neck", [0.0, 1.548, -0.025], [0.085, 0.075, 0.085], false, false);
		{
			let c = [0.0, 1.7, 0.005];
			let (w, h, d) = (0.175, 0.235, 0.2);
			block(&mut parts, "Head", c, [w, h, d], false, false);
			block(&mut parts, "Head", [c[0], c[1] + h * 0.16, c[2] + d / 2.0 + 0.004], [w * 0.86, h * 0.2, 0.012], true, false);
			block(&mut parts, "Head", [c[0], c[1] - h * 0.05, c[2] + d / 2.0 + 0.02], [0.04, 0.06, 0.045], false, false);
		}
		for side in ["Left", "Right"] {
			let s = if side == "Left" { 1.0 } else { -1.0 };
			let right = s < 0.0;
			let ankle = jr(&format!("{side}Foot"));
			let tip = rig().tip(&format!("{side}Foot"));
			let j = |n: &str| format!("{side}{n}");
			limb(&mut parts, &j("Arm"), jr(&j("Arm")), jr(&j("ForeArm")), 0.09, 0.095, right);
			limb(&mut parts, &j("ForeArm"), jr(&j("ForeArm")), jr(&j("Hand")), 0.078, 0.082, right);
			limb(&mut parts, &j("Hand"), jr(&j("Hand")), rig().tip(&j("Hand")), 0.04, 0.095, right);
			limb(&mut parts, &j("UpLeg"), jr(&j("Leg")), jr(&j("UpLeg")), 0.13, 0.135, right);
			limb(&mut parts, &j("Leg"), [ankle[0], ankle[1] - 0.012, ankle[2]], jr(&j("Leg")), 0.1, 0.105, right);
			let centre = [s * ankle[0].abs(), 0.04, (tip[2] + ankle[2] - 0.06) / 2.0];
			let size = [0.1, 0.08, tip[2] - ankle[2] + 0.06];
			block(&mut parts, &j("Foot"), centre, size, false, right);
			block(&mut parts, &j("Foot"), [centre[0], centre[1], centre[2] + size[2] / 2.0 - 0.0355], [size[0] + 0.004, size[1] + 0.004, 0.075], true, false);
			for (joint, k) in [("Arm", 0.075), ("ForeArm", 0.065), ("Hand", 0.055), ("UpLeg", 0.105), ("Leg", 0.085), ("Foot", 0.07)] {
				block(&mut parts, &j(joint), jr(&j(joint)), [k, k, k], true, false);
			}
		}
		parts
	})
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![]
}
