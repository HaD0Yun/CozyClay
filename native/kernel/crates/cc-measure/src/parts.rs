//! An object's own boxes (src/sculpt-report.js, the "Box check" of the base's sculpt receipt), in the object's own
//! frame: floating parts, parts hidden inside another, parts below the object's base, and how high its lowest point
//! is over that base. Plain boxes only (the kernel interprets nothing else).

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::model::ObjectRecord;
use cc_doc::Value;

use crate::geom::{self, V3};
use crate::{Fact, FactKind};

const GAP: f64 = 0.01;
const MAX_IDS: usize = 5;

fn cm(v: f64) -> f64 {
	let r = math::round(v * 100.0) / 100.0;
	if r == 0.0 {
		0.0
	} else {
		r
	}
}

struct Part {
	id: String,
	size: V3,
	position: V3,
	rotation: geom::M3,
	min: V3,
	max: V3,
}

fn part_of(p: &cc_doc::model::SculptPart) -> Part {
	let rotation = geom::euler_xyz_deg(p.rotation[0], p.rotation[1], p.rotation[2]);
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for sx in [-1.0, 1.0] {
		for sy in [-1.0, 1.0] {
			for sz in [-1.0, 1.0] {
				let c = geom::add(p.position, geom::mul_v(&rotation, [sx * p.size[0] / 2.0, sy * p.size[1] / 2.0, sz * p.size[2] / 2.0]));
				for k in 0..3 {
					min[k] = min[k].min(c[k]);
					max[k] = max[k].max(c[k]);
				}
			}
		}
	}
	Part { id: p.id.clone(), size: p.size, position: p.position, rotation, min, max }
}

fn near(a: &Part, b: &Part) -> bool {
	(0..3).all(|k| a.min[k] <= b.max[k] + GAP && b.min[k] <= a.max[k] + GAP)
}

/// Every corner of `part` inside `other`'s box.
fn inside(part: &Part, other: &Part) -> bool {
	let limit = [other.size[0] / 2.0, other.size[1] / 2.0, other.size[2] / 2.0];
	let back = [[other.rotation[0][0], other.rotation[1][0], other.rotation[2][0]], [other.rotation[0][1], other.rotation[1][1], other.rotation[2][1]], [other.rotation[0][2], other.rotation[1][2], other.rotation[2][2]]];
	for sx in [-1.0, 1.0] {
		for sy in [-1.0, 1.0] {
			for sz in [-1.0, 1.0] {
				let c = geom::add(part.position, geom::mul_v(&part.rotation, [sx * part.size[0] / 2.0, sy * part.size[1] / 2.0, sz * part.size[2] / 2.0]));
				let local = geom::mul_v(&back, geom::sub(c, other.position));
				if (0..3).any(|k| local[k].abs() > limit[k]) {
					return false;
				}
			}
		}
	}
	true
}

fn list(ids: &[String]) -> String {
	let more = ids.len().saturating_sub(MAX_IDS);
	let shown = ids.iter().take(MAX_IDS).cloned().collect::<Vec<_>>().join(", ");
	if more > 0 {
		format!("{shown} +{more} more")
	} else {
		shown
	}
}

/// The `parts` fact of one interpreted object, or none when it has nothing to say.
pub fn object_fact(o: &ObjectRecord, last_frame: u32) -> Option<Fact> {
	let parts: Vec<Part> = o.parts.iter().map(part_of).collect();
	if parts.is_empty() {
		return None;
	}
	let floating: Vec<String> = if parts.len() < 2 { vec![] } else { parts.iter().enumerate().filter(|(i, p)| !parts.iter().enumerate().any(|(j, q)| j != *i && near(p, q))).map(|(_, p)| p.id.clone()).collect() };
	let hidden: Vec<String> = parts.iter().enumerate().filter(|(i, p)| parts.iter().enumerate().any(|(j, q)| j != *i && inside(p, q))).map(|(_, p)| p.id.clone()).collect();
	let below: Vec<String> = parts.iter().filter(|p| p.min[1] < -GAP).map(|p| p.id.clone()).collect();
	let lowest = cm(parts.iter().map(|p| p.min[1]).fold(f64::INFINITY, f64::min));
	let mut clauses = Vec::new();
	for (label, ids) in [("floating (touch nothing)", &floating), ("hidden inside another part", &hidden), ("below the floor", &below)] {
		if !ids.is_empty() {
			clauses.push(format!("{label}: {}", list(ids)));
		}
	}
	let lifted = lowest > GAP;
	if lifted {
		clauses.push(format!("lowest point {} m over the object's base (y 0)", fmt_number(lowest)));
	}
	if clauses.is_empty() {
		return None;
	}
	let ids = |l: &[String]| Value::Arr(l.iter().map(|s| Value::str(s.clone())).collect());
	let mut data = vec![("floating", ids(&floating)), ("hidden", ids(&hidden)), ("below", ids(&below))];
	if lifted {
		data.push(("lowestM", Value::num(lowest)));
	}
	Some(Fact { kind: FactKind::Parts, subject: o.id.clone(), frames: (0, last_frame), text: clauses.join("; "), data: Value::obj(data) })
}
