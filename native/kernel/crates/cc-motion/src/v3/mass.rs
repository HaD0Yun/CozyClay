//! src/motion3/mass.js. What a scene object weighs, kg, for the arm that holds it (#816). The spec says it
//! (spec.objects[id].mass), else a small sphere is a ball (BALL kg: a baseball is 0.145), else its parts' volumes at
//! DENSITY (wood, a filled box). A group weighs what its bodies do. Ported as it is: a default for one kind of object
//! (rules 1, 2).
use super::edit_vals::{finite, get};
use super::object_pose::parts_of;
use super::shapes::{shape_of, Entry, Shape};
use crate::math as jm;
use cc_doc::json::Value;

const BALL: f64 = 0.15;
const BALL_SIZE: f64 = 0.12;
const DENSITY: f64 = 400.0;
const MIN: f64 = 0.02;
const MAX: f64 = 60.0;

fn volume_of(entry: &Value) -> f64 {
	let e = Entry::from_value(entry);
	match shape_of(&e) {
		Shape::Sphere { r } => (4.0 / 3.0) * jm::PI * jm::pow(r, 3.0),
		Shape::Cylinder { r, h } => jm::PI * r * r * h,
		Shape::Box => 8.0 * e.body.half[0] * e.body.half[1] * e.body.half[2],
	}
}

/// massOf(spec, scene, id), kg.
pub fn mass_of(spec: &Value, scene: &Value, id: &str) -> f64 {
	if let Some(given) = finite(get(get(get(spec, "objects"), id), "mass")) {
		return given;
	}
	let parts: Vec<&Value> = parts_of(scene, id).iter().map(|k| get(get(scene, "objects"), k)).collect();
	if parts.len() == 1 {
		if let Shape::Sphere { r } = shape_of(&Entry::from_value(parts[0])) {
			if 2.0 * r < BALL_SIZE {
				return BALL;
			}
		}
	}
	let kg = parts.iter().fold(0.0, |sum, e| sum + volume_of(e) * DENSITY);
	jm::min(MAX, jm::max(MIN, kg))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn masses() {
		let scene = parse(r#"{"objects":{"ball":{"renderer":"sphere","half":[0.04,0.04,0.04]},"box":{"half":[0.1,0.1,0.1]},"crate":{"half":[1,1,1]},"a":{"half":[0.1,0.05,0.1],"ancestors":["g"]},"b":{"renderer":"cylinder","half":[0.1,0.1,0.1],"ancestors":["g"]}}}"#).unwrap();
		let spec = parse(r#"{"objects":{"box":{"mass":3}}}"#).unwrap();
		assert_eq!(mass_of(&spec, &scene, "ball"), 0.15);
		assert_eq!(mass_of(&spec, &scene, "box"), 3.0);
		assert!((mass_of(&Value::Null, &scene, "box") - 3.2).abs() < 1e-12);
		assert_eq!(mass_of(&Value::Null, &scene, "crate"), 60.0);
		assert_eq!(mass_of(&Value::Null, &scene, "none"), 0.02);
		let g = 8.0 * 0.1 * 0.05 * 0.1 * 400.0 + jm::PI * 0.01 * 0.2 * 400.0;
		assert!((mass_of(&Value::Null, &scene, "g") - g).abs() < 1e-12);
	}
}
