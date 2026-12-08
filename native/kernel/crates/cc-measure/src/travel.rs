//! Facts over time of things that move (CONTRACT.md 20): an object on a travel route, an object that goes with a
//! routed one (its `parent`), and a person who rides one (a cast row's `parent`), placed at each frame as the Studio
//! places them (cc_doc::route, from src/object-path.js and src/object-travel.js). Also the boxes such objects draw at
//! a frame and the carry a rider's drawn box takes, so a picture shows them where the facts say.
//!
//! A fact is a neutral measurement: where the record's origin (the middle of its underside) or the person's spot is
//! at the frames the routes above it are pinned at, and its turn. Nothing else reads these objects: support, overlap
//! and framing facts measure the set without them, and the not-measured list says so (rule 7).

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::model::{Document, Form, ObjectRecord};
use cc_doc::route::{self, Placer, M4};
use cc_doc::Value;

use crate::geom::{self, SolidBox, M3};
use crate::set::{parse_color, SetBox, GREY};
use crate::{path, Fact, FactKind};

/// An object this module places per frame: a sculpt of plain boxes (or, in a human project, one read by its
/// bounding box) that has a route or a group parent and rides no character.
pub fn placed(o: &ObjectRecord, human: bool) -> bool {
	let plain = !o.parts.is_empty() && o.parts.iter().all(|p| p.plain_box);
	let bounded = human && o.footprint.is_some_and(|(w, d)| w > 0.0 && d > 0.0) && o.height.is_some_and(|h| h > 0.0);
	o.renderer == "sculpt" && !o.attached && (o.routed || o.parent.is_some()) && (plain || bounded)
}

fn rot3(m: &M4) -> M3 {
	[[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]]
}

fn r2(v: f64) -> f64 {
	let r = math::round_to(v, 2);
	if r == 0.0 {
		0.0
	} else {
		r
	}
}

/// The boxes of every placed, not hidden object at `frame`, as the set gives a standing object's boxes, each in
/// the world matrix its route and the routes above it give it there.
pub fn boxes_at(doc: &Document, frame: f64) -> Vec<SetBox> {
	let human = doc.form() == Form::Human;
	let placer = Placer::of(doc);
	let mut out = Vec::new();
	for (index, o) in doc.objects().into_iter().enumerate() {
		if !placed(&o, human) || o.hidden {
			continue;
		}
		let Some(m) = placer.world_at(&o.id, frame).or_else(|| placer.authored_of(&o.id)) else { continue };
		let turn = rot3(&m);
		let own = o.color.as_deref().and_then(parse_color);
		let plain = !o.parts.is_empty() && o.parts.iter().all(|p| p.plain_box);
		if !plain {
			let (w, d) = o.footprint.unwrap_or((0.0, 0.0));
			let h = o.height.unwrap_or(0.0);
			let axes = geom::mul_m(&turn, &[[w / 2.0, 0.0, 0.0], [0.0, h / 2.0, 0.0], [0.0, 0.0, d / 2.0]]);
			if let Some(solid) = SolidBox::new(route::apply(&m, [0.0, h / 2.0, 0.0]), axes) {
				let color = o.parts.first().and_then(|p| p.color.as_deref()).and_then(parse_color).or(own).unwrap_or(GREY);
				out.push(SetBox { id: o.id.clone(), part: "bounds".into(), object: index, solid, color });
			}
			continue;
		}
		for p in &o.parts {
			let half = [p.size[0] / 2.0, p.size[1] / 2.0, p.size[2] / 2.0];
			let rp = geom::euler_xyz_deg(p.rotation[0], p.rotation[1], p.rotation[2]);
			let axes = geom::mul_m(&geom::mul_m(&turn, &rp), &[[half[0], 0.0, 0.0], [0.0, half[1], 0.0], [0.0, 0.0, half[2]]]);
			if let Some(solid) = SolidBox::new(route::apply(&m, p.position), axes) {
				let color = p.color.as_deref().and_then(parse_color).or(own).unwrap_or(GREY);
				out.push(SetBox { id: o.id.clone(), part: p.id.clone(), object: index, solid, color });
			}
		}
	}
	out
}

/// The carry of every rider at `frame`: (character id, the matrix that takes where its own numbers put it to where
/// the object it rides has carried it). Riders of an object that does not travel are left out.
pub fn riders_at(doc: &Document, frame: f64) -> Vec<(String, M4)> {
	let placer = Placer::of(doc);
	doc.characters().into_iter().filter(|c| !c.hidden).filter_map(|c| Some((c.id.clone(), placer.carry_at(c.parent.as_deref()?, frame)?))).collect()
}

/// A drawn box carried rigidly by a carry matrix.
pub fn carried_solid(solid: &SolidBox, m: &M4) -> Option<SolidBox> {
	SolidBox::new(route::apply(m, solid.center), geom::mul_m(&rot3(m), &solid.axes))
}

fn label(doc: &Document, id: &str) -> String {
	match doc.object_value(id).and_then(|r| r.get("name")).and_then(Value::as_str).filter(|n| !n.is_empty() && *n != id) {
		Some(name) => format!("{id} \"{name}\""),
		None => id.to_string(),
	}
}

fn frame_text(f: f64) -> String {
	format!("f{}", fmt_number(math::round_to(f, 2)))
}

fn key_value(frame: f64, p: [f64; 3], turn: Option<f64>) -> Value {
	let mut f = vec![("frame", Value::num(math::round_to(frame, 6))), ("x", Value::num(r2(p[0]))), ("y", Value::num(r2(p[1]))), ("z", Value::num(r2(p[2])))];
	if let Some(t) = turn {
		f.push(("turn", Value::num(r2(wrap(t)))));
	}
	Value::obj(f)
}

fn wrap(deg: f64) -> f64 {
	let w = math::modulo(deg + 180.0, 360.0) - 180.0;
	if w == 0.0 {
		0.0
	} else {
		w
	}
}

fn last_frame(doc: &Document) -> u32 {
	doc.frame_count().max(1) - 1
}

/// One `travel` fact for each placed object that moves and each rider of one: its place at its key frames.
pub fn travel_facts(doc: &Document) -> Vec<Fact> {
	let human = doc.form() == Form::Human;
	let placer = Placer::of(doc);
	let mut out = Vec::new();
	let end = last_frame(doc);
	for o in doc.objects() {
		if !placed(&o, human) || o.hidden || !placer.moves(&o.id) {
			continue;
		}
		let frames = route::carried_key_frames(doc, &o.id);
		let keys: Vec<(f64, [f64; 3], Option<f64>)> = frames.iter().filter(|f| **f <= end as f64).filter_map(|f| placer.world_at(&o.id, *f).map(|m| (*f, route::apply(&m, [0.0, 0.0, 0.0]), route::yaw_of(&m)))).collect();
		if keys.is_empty() {
			continue;
		}
		let steps: Vec<String> = keys.iter().map(|(f, p, t)| format!("{} ({}, {}, {}){}", frame_text(*f), fmt_number(r2(p[0])), fmt_number(r2(p[1])), fmt_number(r2(p[2])), t.map(|t| format!(" turn {}", fmt_number(math::round(wrap(t))))).unwrap_or_default())).collect();
		let distance = path_length(&placer, &o.id, keys.last().map(|k| k.0).unwrap_or(0.0));
		let how = match &o.parent {
			Some(parent) if placer.moves(parent) => format!("goes with {}", label(doc, parent)),
			_ => "on its route".to_string(),
		};
		let first = keys.first().map(|k| k.0).unwrap_or(0.0);
		let last = keys.last().map(|k| k.0).unwrap_or(0.0);
		out.push(Fact {
			kind: FactKind::Travel,
			subject: o.id.clone(),
			frames: (math::floor(first) as u32, (math::ceil(last) as u32).min(end)),
			text: format!("{how}: {}; {} m travelled", steps.join(" -> "), fmt_number(r2(distance))),
			data: Value::obj(vec![("distanceM", Value::num(r2(distance))), ("keys", Value::Arr(keys.iter().map(|(f, p, t)| key_value(*f, *p, *t)).collect()))]),
		});
	}
	for c in doc.characters() {
		let Some(parent) = c.parent.clone() else { continue };
		if c.hidden || !placer.moves(&parent) {
			continue;
		}
		let frames = route::carried_key_frames(doc, &parent);
		let spot = |f: f64| -> Option<[f64; 3]> {
			let own = if c.is_box_person() {
				let pl = path::root_path(&c, f);
				[pl.x, pl.y, pl.z]
			} else {
				[c.x, c.y, c.z]
			};
			Some(route::apply(&placer.carry_at(&parent, f)?, own))
		};
		let keys: Vec<(f64, [f64; 3])> = frames.iter().filter(|f| **f <= end as f64).filter_map(|f| spot(*f).map(|p| (*f, p))).collect();
		if keys.is_empty() {
			continue;
		}
		let whose = if c.is_box_person() { "its spot" } else { "its row's spot, its body motion carried with it" };
		let steps: Vec<String> = keys.iter().map(|(f, p)| format!("{} ({}, {})", frame_text(*f), fmt_number(r2(p[0])), fmt_number(r2(p[2])))).collect();
		let first = keys.first().map(|k| k.0).unwrap_or(0.0);
		let last = keys.last().map(|k| k.0).unwrap_or(0.0);
		out.push(Fact {
			kind: FactKind::Travel,
			subject: c.id.clone(),
			frames: (math::floor(first) as u32, (math::ceil(last) as u32).min(end)),
			text: format!("rides {}: {whose} {}", label(doc, &parent), steps.join(" -> ")),
			data: Value::obj(vec![("rides", Value::str(parent.clone())), ("keys", Value::Arr(keys.iter().map(|(f, p)| key_value(*f, *p, None)).collect()))]),
		});
	}
	out
}

/// How far the origin travels from frame 0 to `to`, summed over whole frames.
fn path_length(placer: &Placer, id: &str, to: f64) -> f64 {
	let mut total = 0.0;
	let mut last: Option<[f64; 3]> = None;
	let steps = math::ceil(to) as i64;
	for f in 0..=steps.max(0) {
		let frame = (f as f64).min(to);
		if let Some(m) = placer.world_at(id, frame) {
			let p = route::apply(&m, [0.0, 0.0, 0.0]);
			if let Some(q) = last {
				total += math::hypot3(p[0] - q[0], p[1] - q[1], p[2] - q[2]);
			}
			last = Some(p);
		}
	}
	total
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_routed_box_is_drawn_and_told_where_its_route_puts_it() {
		let text = r##"{"app":"cozyclay","kind":"project","version":5,"form":"box","scenes":{"version":5,"activeSceneId":"s","scenes":[{"id":"s","name":"S","objects":[
			{"id":"a","name":"cart","renderer":"sculpt","x":0,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,
			 "path":{"points":[{"x":0,"y":0,"z":0},{"x":10,"y":0,"z":0}],"speed":2.5},"parent":null,"attach":null,"hidden":false,
			 "recipe":{"version":1,"parts":[{"id":"b1","shape":"box","size":[1,1,1],"position":[0,0.5,0],"rotation":[0,0,0],"color":"#ff0000","roundness":0.1}]}}],
			"shotDocument":{"version":8,"frameCount":240,"waypoints":[],"shots":[]},"stage":{"characters":[]}}]}}"##;
		let doc = Document::parse(text).unwrap();
		let boxes = boxes_at(&doc, 48.0);
		assert_eq!(boxes.len(), 1);
		assert!((boxes[0].solid.center[0] - 5.0).abs() < 1e-9, "{:?}", boxes[0].solid.center);
		let facts = travel_facts(&doc);
		assert_eq!(facts.len(), 1);
		assert!(facts[0].text.starts_with("on its route: f0 (0, 0, 0) turn 90 -> f96 (10, 0, 0) turn 90"), "{}", facts[0].text);
	}
}
