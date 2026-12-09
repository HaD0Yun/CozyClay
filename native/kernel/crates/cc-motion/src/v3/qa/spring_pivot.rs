//! qa/spring-pivot.js. Measured, not judged (output.observations.spring): a carried spring object swings about its base
//! (compiler/spring.js), so a base far from the hand puts the pivot out there and every arm swing and wrist turn shakes
//! it harder (a bag carried by its far end: the drive about 1.9x). One line per carry whose base sits PIVOT_FAR m or
//! more from its prop origin (the hand socket), measured mid-carry.
use super::seam_b::{cm, entries, fx, js_str, truthy, v3_of, Out};
use crate::math as jm;

/// How far from the hand a spring object's base may sit before the observation, m.
const PIVOT_FAR: f64 = 0.15;

/// observations.spring: ["SPRING_PIVOT <id>: base is 0.30 m from the hand; ..."], or None when every spring carry
/// pivots at the hand.
pub fn spring_pivots(out: &dyn Out) -> Option<Vec<String>> {
	let spec = out.spec();
	let mut lines = Vec::new();
	for (id, o) in entries(spec.get("objects")) {
		if !truthy(o.get("spring")) || !out.is_carried(&o) || !truthy(spec.get("props").get(&js_str(o.get("prop")))) {
			continue;
		}
		let (grab, release) = out.span_of(&o);
		let f = jm::round((grab + release) / 2.0) as i64;
		let Some(base) = out.base_pose_at(&id, f) else { continue };
		let d = cm::dist(v3_of(base.get("pos")), out.prop_origin(&out.frame_at(f).s, &o));
		if d >= PIVOT_FAR {
			lines.push(format!("SPRING_PIVOT {}: base is {} m from the hand; the swing pivots there, so put the base at the hand with at/along", id, fx(d, 2)));
		}
	}
	if lines.is_empty() {
		None
	} else {
		Some(lines)
	}
}
