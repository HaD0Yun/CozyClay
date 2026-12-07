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

/// The turn of a part as the base's report composes it (src/sculpt-matrix.js composeMatrix: each angle is
/// `deg * (Math.PI / 180)`, then the XYZ Euler matrix), as rows.
fn compose_rotation(deg: V3) -> geom::M3 {
	let k = math::PI / 180.0;
	let (x, y, z) = (deg[0] * k, deg[1] * k, deg[2] * k);
	let (a, b) = (math::cos(x), math::sin(x));
	let (c, d) = (math::cos(y), math::sin(y));
	let (e, f) = (math::cos(z), math::sin(z));
	let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
	[[c * e, -c * f, d], [af + be * d, ae - bf * d, -b * c], [bf - ae * d, be + af * d, a * c]]
}

fn part_of(p: &cc_doc::model::SculptPart) -> Part {
	let rotation = compose_rotation(p.rotation);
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

/// Every corner of `part` inside `other`'s box, in the base's own order of arithmetic (src/sculpt-report.js inside:
/// `multiply(invertRigid(other.matrix), part.matrix)` applied to each corner), so a corner lying exactly on a face
/// of the other part falls on the same side as on the base.
fn inside(part: &Part, other: &Part) -> bool {
	let limit = [other.size[0] / 2.0, other.size[1] / 2.0, other.size[2] / 2.0];
	let (rp, ro) = (&part.rotation, &other.rotation);
	// invertRigid: the turn transposed, and the move as minus the transposed turn of the other's place
	let back = [[ro[0][0], ro[1][0], ro[2][0]], [ro[0][1], ro[1][1], ro[2][1]], [ro[0][2], ro[1][2], ro[2][2]]];
	let t = other.position;
	let back_move = [-(back[0][0] * t[0] + back[0][1] * t[1] + back[0][2] * t[2]), -(back[1][0] * t[0] + back[1][1] * t[1] + back[1][2] * t[2]), -(back[2][0] * t[0] + back[2][1] * t[1] + back[2][2] * t[2])];
	// multiply: each entry summed in row order, the fourth column last
	let mut m = [[0.0; 3]; 3];
	let mut mv = [0.0; 3];
	for row in 0..3 {
		for col in 0..3 {
			m[row][col] = back[row][0] * rp[0][col] + back[row][1] * rp[1][col] + back[row][2] * rp[2][col];
		}
		mv[row] = back[row][0] * part.position[0] + back[row][1] * part.position[1] + back[row][2] * part.position[2] + back_move[row];
	}
	let half = [part.size[0] / 2.0, part.size[1] / 2.0, part.size[2] / 2.0];
	for x in [-half[0], half[0]] {
		for y in [-half[1], half[1]] {
			for z in [-half[2], half[2]] {
				// applyMatrix
				if (0..3).any(|k| (m[k][0] * x + m[k][1] * y + m[k][2] * z + mv[k]).abs() > limit[k]) {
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
