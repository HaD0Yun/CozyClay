//! The set: every interpreted, not hidden object of the active scene as its plain boxes, straight from the records
//! (CONTRACT.md 4.2, 9). Nothing drawn is read. The three questions src/box-person-path.js asks of a set view
//! (src/box-person-probe.js setView) are answered here from the boxes: `column`, `along`, `front`.

use cc_doc::math;
use cc_doc::model::{Document, Form, ObjectRecord};

use crate::geom::{self, SolidBox, M3, V3};

/// One part of one object, placed in the world.
#[derive(Clone, Debug)]
pub struct SetBox {
	/// The object record's id.
	pub id: String,
	/// The part's id inside the recipe.
	pub part: String,
	/// The index of the object in `Set::objects`.
	pub object: usize,
	pub solid: SolidBox,
	/// The colour it is drawn in: the part's, else the object's, else the Studio's grey.
	pub color: [u8; 3],
}

/// One vertical interval of one box on a vertical line.
#[derive(Clone, Debug, PartialEq)]
pub struct Interval {
	pub id: String,
	pub bottom: f64,
	pub top: f64,
}

/// The measured and drawn set of a document.
#[derive(Clone, Debug, Default)]
pub struct Set {
	/// Interpreted, not hidden objects, in document order.
	pub objects: Vec<ObjectRecord>,
	/// Their parts in document order, each object's parts in recipe order.
	pub boxes: Vec<SetBox>,
	/// (id, name) of every object record of the scene, for labels.
	pub names: Vec<(String, String)>,
	/// The objects of a human project read by their bounding box (CONTRACT-HUMAN.md 2.4): a sculpt whose parts are
	/// not all plain boxes, with no parent, route or carrier, is one box `footprint.width x height x footprint.depth`
	/// with its underside's middle on the object's origin. Every fact that reads one says so.
	pub bounded: Vec<String>,
}

/// Whether a human project reads this object by its bounding box (CONTRACT-HUMAN.md 2.4).
pub fn bounded(o: &ObjectRecord) -> bool {
	o.renderer == "sculpt" && !o.interpreted() && !o.routed && !o.attached && o.parent.is_none() && o.footprint.is_some_and(|(w, d)| w > 0.0 && d > 0.0) && o.height.is_some_and(|h| h > 0.0)
}

/// The Studio's grey for a record or a person without a colour (src/object-colors.js GREY_BOX).
pub const GREY: [u8; 3] = [0xc2, 0xc6, 0xc8];

/// "#rrggbb" (or "#rgb") as bytes; none for anything else.
pub fn parse_color(text: &str) -> Option<[u8; 3]> {
	let hex = text.strip_prefix('#')?;
	let digit = |c: u8| -> Option<u8> {
		match c {
			b'0'..=b'9' => Some(c - b'0'),
			b'a'..=b'f' => Some(c - b'a' + 10),
			b'A'..=b'F' => Some(c - b'A' + 10),
			_ => None,
		}
	};
	let b = hex.as_bytes();
	match b.len() {
		6 => Some([digit(b[0])? * 16 + digit(b[1])?, digit(b[2])? * 16 + digit(b[3])?, digit(b[4])? * 16 + digit(b[5])?]),
		3 => Some([digit(b[0])? * 17, digit(b[1])? * 17, digit(b[2])? * 17]),
		_ => None,
	}
}

/// The object's turn and scale as one matrix (src/box-person-probe.js recordMatrix without the move).
pub fn object_matrix(o: &ObjectRecord) -> M3 {
	let r = geom::euler_xyz_deg(o.rot_x, o.rot, o.rot_z);
	geom::mul_m(&r, &[[o.scale_x, 0.0, 0.0], [0.0, o.scale_y, 0.0], [0.0, 0.0, o.scale_z]])
}

impl Set {
	pub fn of(doc: &Document) -> Set {
		let all = doc.objects();
		let names = all.iter().map(|o| (o.id.clone(), o.name.clone())).collect();
		let mut set = Set { names, ..Set::default() };
		let human = doc.form() == Form::Human;
		for o in all.into_iter().filter(|o| (o.interpreted() || (human && bounded(o))) && !o.hidden) {
			let m = object_matrix(&o);
			let at = [o.x, o.y, o.z];
			let own = o.color.as_deref().and_then(parse_color);
			let index = set.objects.len();
			if !o.interpreted() {
				// the bounding box: one box on the origin, in the object's turn and scale, its colour the first part's
				let (w, d) = o.footprint.unwrap_or((0.0, 0.0));
				let h = o.height.unwrap_or(0.0);
				let axes = geom::mul_m(&m, &[[w / 2.0, 0.0, 0.0], [0.0, h / 2.0, 0.0], [0.0, 0.0, d / 2.0]]);
				if let Some(solid) = SolidBox::new(geom::add(at, geom::mul_v(&m, [0.0, h / 2.0, 0.0])), axes) {
					let color = o.parts.first().and_then(|p| p.color.as_deref()).and_then(parse_color).or(own).unwrap_or(GREY);
					set.boxes.push(SetBox { id: o.id.clone(), part: "bounds".into(), object: index, solid, color });
				}
				set.bounded.push(o.id.clone());
				set.objects.push(o);
				continue;
			}
			for p in &o.parts {
				let half = [p.size[0] / 2.0, p.size[1] / 2.0, p.size[2] / 2.0];
				let rp = geom::euler_xyz_deg(p.rotation[0], p.rotation[1], p.rotation[2]);
				let axes = geom::mul_m(&geom::mul_m(&m, &rp), &[[half[0], 0.0, 0.0], [0.0, half[1], 0.0], [0.0, 0.0, half[2]]]);
				let center = geom::add(at, geom::mul_v(&m, p.position));
				// a part with no volume (a zero side or a zero scale) fills nothing and is left out
				if let Some(solid) = SolidBox::new(center, axes) {
					let color = p.color.as_deref().and_then(parse_color).or(own).unwrap_or(GREY);
					set.boxes.push(SetBox { id: o.id.clone(), part: p.id.clone(), object: index, solid, color });
				}
			}
			set.objects.push(o);
		}
		set
	}

	/// What every box fills on the vertical line at (x, z), boxes in set order. The ends are told to the nanometre:
	/// the arithmetic that finds where the line leaves a box leaves noise in the last bits (a 0.9 m box on the floor
	/// ends at 0.9000000000000001 for some of its other sides), and a rule that compares an end with a limit (the
	/// rest reach, the touch distance) reads the records' number, not that noise.
	pub fn column(&self, x: f64, z: f64) -> Vec<Interval> {
		let nm = |v: f64| math::round(v * 1e9) / 1e9;
		self.boxes.iter().filter_map(|b| geom::column_interval(&b.solid, x, z).map(|(bottom, top)| Interval { id: b.id.clone(), bottom: nm(bottom), top: nm(top) })).collect()
	}

	/// What a level ray from `origin` along (dx, dz) meets within `far`: (object id, distance), nearest first. A box
	/// counts where the ray enters it from outside (the face that looks toward the ray), as the page's ray against a
	/// drawn front face does; a ray that starts inside a box does not meet it.
	pub fn along(&self, origin: V3, dir_xz: (f64, f64), far: f64) -> Vec<(String, f64)> {
		let dir = geom::normalize([dir_xz.0, 0.0, dir_xz.1]);
		let mut hits: Vec<(String, f64)> = Vec::new();
		for b in &self.boxes {
			if let Some((t_in, t_out)) = b.solid.line(origin, dir) {
				if t_in > 0.0 && t_in <= t_out && t_in <= far {
					hits.push((b.id.clone(), t_in));
				}
			}
		}
		hits.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
		hits
	}

	/// The yaw in degrees of an object's front, its local +z, wherever it stands; none for an unknown object or a
	/// front that points straight up or down.
	pub fn front(&self, id: &str) -> Option<f64> {
		let o = self.objects.iter().find(|o| o.id == id)?;
		let m = object_matrix(o);
		let (e8, e10) = (m[0][2], m[2][2]);
		if math::hypot(e8, e10) < 1e-6 {
			return None;
		}
		Some(math::atan2(e8, e10) / (math::PI / 180.0))
	}

	/// `sculpt-k2 "bench"` for a named object, its id when the name is the id or empty, `the floor` for none
	/// (src/box-person-path.js boxPersonFacts label).
	pub fn label(&self, id: Option<&str>) -> String {
		let Some(id) = id else { return "the floor".to_string() };
		let base = match self.names.iter().find(|(i, _)| i == id) {
			Some((_, name)) if !name.is_empty() && name != id => format!("{id} \"{}\"", js_slice(name, 40)),
			_ => id.to_string(),
		};
		format!("{base}{}", self.bounded_note(id))
	}

	/// ` (its bounding box)` after an object a human project reads by its bounding box (CONTRACT-HUMAN.md 2.4), else
	/// nothing.
	pub fn bounded_note(&self, id: &str) -> &'static str {
		if self.bounded.iter().any(|b| b == id) {
			" (its bounding box)"
		} else {
			""
		}
	}
}

/// The first `n` UTF-16 units of a text, as JavaScript's `slice(0, n)` (a pair is never split here: a character
/// that would cross the end is left out).
pub fn js_slice(text: &str, n: usize) -> String {
	let mut units = 0;
	let mut out = String::new();
	for c in text.chars() {
		units += c.len_utf16();
		if units > n {
			break;
		}
		out.push(c);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn colours_parse() {
		assert_eq!(parse_color("#c2c6c8"), Some(GREY));
		assert_eq!(parse_color("#fff"), Some([255, 255, 255]));
		assert_eq!(parse_color("red"), None);
	}
}
