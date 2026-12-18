//! engine-simple/parts.js (165 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion parts` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

const RAD: f64 = PI / 180.0;
fn vec3_ok(v: &JsVal) -> bool {
	jsv::is_arr(v) && jsv::len(v) == 3 && jsv::items(v).iter().all(jsv::finite)
}
/// The turn of a part ([x, y, z] degrees, the Studio's XYZ) as a quaternion.
fn turn_of(t: &JsVal) -> Q {
	if !vec3_ok(t) {
		return Q_IDENTITY;
	}
	let t = jsv::vec3(t);
	q_mul(q_mul(q_axis_angle([1.0, 0.0, 0.0], t[0] * RAD), q_axis_angle([0.0, 1.0, 0.0], t[1] * RAD)), q_axis_angle([0.0, 0.0, 1.0], t[2] * RAD))
}

/// `checkParts(parts, where)`: throws on parts that cannot be read; where: the text that names the prop.
pub fn check_parts(parts: &JsVal, where_: &str) -> Res<()> {
	if !jsv::is_arr(parts) || jsv::len(parts) == 0 {
		return jsv::fail(&format!("{where_}.parts: want a list of {{ name, at: [x, y, z], size: [w, h, d], turn?: [x, y, z] }}"));
	}
	for (i, b) in jsv::items(parts).iter().enumerate() {
		let name = b.get("name");
		let size = b.get("size");
		let bad = !jsv::truthy(b) || !name.str().is_some_and(|n| !n.is_empty()) || !vec3_ok(b.get("at")) || !vec3_ok(size) || jsv::f64s(size).iter().any(|v| *v <= 0.0) || (*b.get("turn") != JsVal::Undef && !vec3_ok(b.get("turn")));
		if bad {
			return jsv::fail(&format!("{where_}.parts[{i}]: want {{ name, at: [x, y, z], size: [w, h, d] over 0, turn?: [x, y, z] degrees }}, got {}", jsv::stringify(b)));
		}
	}
	Ok(())
}

/// partBoxes on a scene prop's `parts` as written: [{ name, names, c, q, h }] in its own frame, or null.
pub fn part_boxes_js(parts: &JsVal) -> Res<JsVal> {
	if !jsv::is_arr(parts) || jsv::len(parts) == 0 {
		return Ok(JsVal::Null);
	}
	let mut out = Vec::new();
	for b in jsv::items(parts) {
		let Some(name) = b.get("name").str().map(|x| x.to_string()) else { return jsv::fail("b.name.split is not a function") };
		let mut names = vec![JsVal::Str(name.clone())];
		for n in name.split('+') {
			let v = JsVal::Str(n.to_string());
			if !names.contains(&v) {
				names.push(v);
			}
		}
		let (at, size) = (b.get("at"), b.get("size"));
		if !jsv::is_arr(at) || !jsv::is_arr(size) {
			return jsv::fail("b.at.slice is not a function");
		}
		out.push(jsv::obj(vec![("name", JsVal::Str(name)), ("names", JsVal::set(names)), ("c", at.clone()), ("q", jsv::q4(turn_of(b.get("turn")))), ("h", jsv::arr(jsv::items(size).iter().map(|v| jsv::n(jsv::num(v) / 2.0)).collect()))]));
	}
	Ok(jsv::arr(out))
}

/// `partBoxes(p)`: the boxes of a scene prop's parts in its own frame, or null when it has none.
pub fn part_boxes(p: &Prop) -> Res<JsVal> {
	part_boxes_js(p.parts.as_ref().unwrap_or(&JsVal::Undef))
}

/// `partOf(boxes, name, propId, where)`: the box of part `name`; a refusal lists the parts there are.
pub fn part_of(boxes: &JsVal, name: &String, prop_id: &String, where_: &String) -> Res<JsVal> {
	part_of_js(boxes, &JsVal::Str(name.clone()), &JsVal::Str(prop_id.clone()), where_)
}

/// partOf with the part name and the prop id as the JS values written.
pub fn part_of_js(boxes: &JsVal, name: &JsVal, prop_id: &JsVal, where_: &str) -> Res<JsVal> {
	let pid = jsv::text(prop_id);
	if !jsv::truthy(boxes) {
		return jsv::refuse(format!("engine-simple: {where_}: part {} of {pid}: {pid} has no parts (the Studio has drawn none for it, or its shape is its box); give at from its centre instead", jsv::stringify(name)));
	}
	let list = jsv::items(boxes);
	let has = |b: &JsVal| match b.get("names") {
		JsVal::Set(s) => s.iter().any(|x| jsv::same(x, name)),
		_ => false,
	};
	let found = list.iter().find(|b| jsv::same(b.get("name"), name)).or_else(|| list.iter().find(|b| has(b)));
	match found {
		Some(b) => Ok(b.clone()),
		None => jsv::refuse(format!("engine-simple: {where_}: {pid} has no part {}; its parts: {}", jsv::stringify(name), list.iter().map(|b| jsv::text(b.get("name"))).collect::<Vec<_>>().join(", "))),
	}
}

fn to_local(b: &JsVal, v: V3) -> V3 {
	q_rotate(q_conj(jsv::quat(b.get("q"))), sub(v, jsv::vec3(b.get("c"))))
}

/// `partDistance(b, v)`: signed distance from a prop-frame point to a part's box (below 0 inside it).
pub fn part_distance(b: &JsVal, v: V3) -> f64 {
	let l = to_local(b, v);
	let h = jsv::vec3(b.get("h"));
	let d = [l[0].abs() - h[0], l[1].abs() - h[1], l[2].abs() - h[2]];
	hypot(&d.map(|x| max(x, 0.0))) + min(0.0, max_of(&d))
}

/// `nearestPart(boxes, v)`: { d, part } of the nearest part, or null with no boxes.
pub fn nearest_part(boxes: &JsVal, v: V3) -> JsVal {
	let mut best: Option<(f64, JsVal)> = None;
	for b in jsv::items(boxes) {
		let d = max(0.0, part_distance(&b, v));
		if best.as_ref().is_none_or(|(bd, _)| d < *bd) {
			best = Some((d, b.get("name").clone()));
		}
	}
	best.map(|(d, part)| jsv::obj(vec![("d", jsv::n(d)), ("part", part)])).unwrap_or(JsVal::Null)
}

/// `spanAt(b, x, z)`: a part's box on the vertical line through prop-frame [x, z]: [underside, top], or null.
pub fn span_at(b: &JsVal, x: f64, z: f64) -> Res<Option<Vec<f64>>> {
	let o = to_local(b, [x, 0.0, z]);
	let d = q_rotate(q_conj(jsv::quat(b.get("q"))), [0.0, 1.0, 0.0]);
	let h = jsv::vec3(b.get("h"));
	let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
	for k in 0..3 {
		if d[k].abs() < 1e-12 {
			if o[k].abs() > h[k] {
				return Ok(None);
			}
			continue;
		}
		let t1 = (-h[k] - o[k]) / d[k];
		let t2 = (h[k] - o[k]) / d[k];
		lo = max(lo, min(t1, t2));
		hi = min(hi, max(t1, t2));
	}
	Ok(if lo <= hi { Some(vec![lo, hi]) } else { None })
}

/// `topAt(b, x, z)`: the top of a part's box over prop-frame [x, z], or null.
pub fn top_at(b: &JsVal, x: f64, z: f64) -> Res<Option<f64>> {
	Ok(span_at(b, x, z)?.map(|s| s[1]))
}

/// `topUnder(boxes, x, z, most = Infinity)`: the highest drawn top under [x, z] no higher than `most`, or null.
pub fn top_under(boxes: &JsVal, x: f64, z: f64, most: &JsVal) -> Res<Option<f64>> {
	let most = if *most == JsVal::Undef { f64::INFINITY } else { jsv::num(most) };
	let mut top: Option<f64> = None;
	for b in jsv::items(boxes) {
		if let Some(y) = top_at(&b, x, z)? {
			if y <= most + 1e-9 && top.is_none_or(|t| y > t) {
				top = Some(y);
			}
		}
	}
	Ok(top)
}

fn has_part(t: &JsVal) -> bool {
	jsv::truthy(t) && jsv::is_plain(t) && *t.get("part") != JsVal::Undef
}
const FLOOR: [&str; 4] = ["walk", "run", "push", "launch"];

/// placeOf: a place on a part written as the prop's own { on, at, ...rest }, or on a body's part as its joint's.
fn place_of(to: &JsVal, props: &JsVal, where_: &str, bodies: &JsVal, self_: &JsVal) -> Res<JsVal> {
	let on = to.get("on");
	if !jsv::is_str(on) {
		return jsv::refuse(format!("engine-simple: {where_}: {{part}} wants on: propId or characterId, got {}", jsv::stringify(to)));
	}
	let at = to.get("at");
	if *at != JsVal::Undef && !vec3_ok(at) {
		return jsv::refuse(format!("engine-simple: {where_}: at wants [x, y, z], got {}", jsv::stringify(at)));
	}
	let part = to.get("part").clone();
	let mut rest = jsv::spread(to, vec![]);
	jsv::del(&mut rest, "part");
	let off = if at.is_nullish() { [0.0, 0.0, 0.0] } else { jsv::vec3(at) };
	let on_s = on.str().unwrap_or("");
	if !jsv::has(bodies, on_s) {
		let boxes = props.get(on_s);
		let b = part_of_js(if boxes.is_nullish() { &JsVal::Null } else { boxes }, &part, on, where_)?;
		jsv::set(&mut rest, "at", jsv::v3(add(jsv::vec3(b.get("c")), off)));
		return Ok(rest);
	}
	let body = bodies.get(on_s);
	let mut other = rest.clone();
	jsv::del(&mut other, "on");
	let b = crate::m::body_parts::body_part_of_js(body.get("look"), &part, on_s, where_)?;
	let s = jsv::num(body.get("s"));
	let c = jsv::vec3(b.get("c"));
	jsv::set(&mut other, "joint", b.get("name").clone());
	if !jsv::same(on, self_) {
		jsv::set(&mut other, "of", on.clone());
	}
	jsv::set(&mut other, "at", jsv::v3(add([c[0] * s, c[1] * s, c[2] * s], off)));
	Ok(other)
}

/// `resolveParts(spec, def)`: the spec with every place on a part written as a place on the prop or the body's joint.
pub fn resolve_parts(spec: &Spec, def: &Def) -> Res<JsVal> {
	resolve_parts_js(&spec.to_js(), def)
}

/// resolveParts on the spec as a JS value.
pub fn resolve_parts_js(spec: &JsVal, def: &Def) -> Res<JsVal> {
	if !jsv::stringify(spec).contains("\"part\"") {
		return Ok(spec.clone());
	}
	let mut props = JsVal::object(Vec::new());
	for p in &def.props {
		jsv::set(&mut props, &p.id, part_boxes_js(p.parts.as_ref().unwrap_or(&JsVal::Undef))?);
	}
	let mut bodies = JsVal::object(Vec::new());
	for c in &def.characters {
		jsv::set(&mut bodies, &c.id, jsv::obj(vec![("look", def.figure.as_ref().map(|f| jsv::s(f)).unwrap_or(JsVal::Undef)), ("s", jsv::n(c.scale.unwrap_or(1.0)))]));
	}
	let mut out = JsVal::object(Vec::new());
	for (id, acts) in jsv::entries(spec) {
		if !jsv::is_arr(&acts) {
			jsv::set(&mut out, &id, acts);
			continue;
		}
		let mut list = Vec::new();
		for a in jsv::items(&acts) {
			let (f, verb, o) = if jsv::is_arr(&a) { (jsv::at(&a, 0), jsv::at(&a, 1), jsv::at(&a, 2)) } else { (JsVal::Undef, JsVal::Undef, JsVal::Undef) };
			if !jsv::truthy(&o) || !jsv::is_obj(&o) {
				list.push(a);
				continue;
			}
			let where_ = format!("{id} {} at frame {}", jsv::text(&verb), jsv::text(&f));
			let mut next = jsv::spread(&o, vec![]);
			let a_prop = |on: &JsVal, what: &str| -> Res<()> {
				let k = jsv::text(on);
				if jsv::has(&bodies, &k) {
					return jsv::refuse(format!("engine-simple: {where_}: {what} wants a part of a prop; {k} is a character, whose drawn parts take a hand, an elbow, a foot or a ride"));
				}
				Ok(())
			};
			let vb = verb.str().unwrap_or("");
			if verb.str().is_some() && vb == "pose" {
				for k in ["hands", "L", "R", "elbowL", "elbowR", "footL", "footR"] {
					if has_part(o.get(k)) {
						jsv::set(&mut next, k, place_of(o.get(k), &props, &where_, &bodies, &JsVal::Str(id.clone()))?);
					}
				}
			}
			if vb == "hold" && jsv::get(&o, "at") != JsVal::Undef {
				let one = |v: &JsVal| -> Res<JsVal> {
					if !has_part(v) {
						return Ok(v.clone());
					}
					a_prop(jsv::or(v.get("on"), o.get("prop")), "a hold's at")?;
					let to = jsv::merge(&jsv::obj(vec![("on", o.get("prop").clone())]), v);
					Ok(place_of(&to, &props, &where_, &JsVal::object(Vec::new()), &JsVal::Null)?.get("at").clone())
				};
				let at = &jsv::get(&o, "at");
				let value = if has_part(at) {
					one(at)?
				} else if !jsv::is_arr(at) && jsv::truthy(at) && jsv::is_obj(at) {
					let mut m = JsVal::object(Vec::new());
					for (k, v) in jsv::entries(at) {
						jsv::set(&mut m, &k, one(&v)?);
					}
					m
				} else {
					at.clone()
				};
				jsv::set(&mut next, "at", value);
			}
			if vb == "ride" && has_part(&o) {
				list.push(jsv::arr(vec![f, verb.clone(), place_of(&o, &props, &where_, &bodies, &JsVal::Str(id.clone()))?]));
				continue;
			}
			if FLOOR.contains(&vb) && has_part(o.get("to")) {
				a_prop(o.get("to").get("on"), "a place on the floor")?;
				jsv::set(&mut next, "to", place_of(o.get("to"), &props, &where_, &JsVal::object(Vec::new()), &JsVal::Null)?);
			}
			if vb == "sit" && *o.get("part") != JsVal::Undef {
				if !jsv::is_str(o.get("on")) {
					return jsv::refuse(format!("engine-simple: {where_}: a sit on a part wants on: propId as well, got {}", jsv::stringify(&o)));
				}
				a_prop(o.get("on"), "a sit on a part")?;
				let boxes = props.get(o.get("on").str().unwrap_or(""));
				part_of_js(if boxes.is_nullish() { &JsVal::Null } else { boxes }, o.get("part"), o.get("on"), &where_)?;
			}
			list.push(jsv::arr(vec![f, verb, next]));
		}
		jsv::set(&mut out, &id, jsv::arr(list));
	}
	Ok(out)
}

/// `withFigure(scene, spec, figure)`: the scene with `figure` when the spec names a part, a joint or a chest.
pub fn with_figure(scene: &JsVal, spec: &JsVal, figure: &JsVal) -> JsVal {
	let text = jsv::stringify(spec);
	if jsv::truthy(figure) && ["\"part\"", "\"joint\"", "\"chest\""].iter().any(|w| text.contains(w)) {
		jsv::spread(scene, vec![("figure", figure.clone())])
	} else {
		scene.clone()
	}
}

/// The most a foot steps up onto a drawn top, and the most its height on the parts changes per frame.
const STEP: f64 = 0.5;
const RATE: f64 = 0.05;

/// `standOnParts(out, marks)`: the body layer's frames (in place) with each foot on the drawn top under it on the frames
/// of an action done on a prop with parts. -> { up, feet: [[left], [right]] } (null where a frame raised nothing).
pub fn stand_on_parts(out: &mut JsVal, marks: &JsVal) -> Res<JsVal> {
	let mut lift = [0.0f64, 0.0];
	let (mut d_up, mut d_l, mut d_r): (Vec<JsVal>, Vec<JsVal>, Vec<JsVal>) = (vec![], vec![], vec![]);
	let mut up = 0.0;
	let frames = jsv::items(out);
	for (f, bf) in frames.iter().enumerate() {
		let m = jsv::at(marks, f);
		let step = |v: f64, to: f64| if f == 0 { to } else { v + max(-RATE, min(RATE, to - v)) };
		let mut feet = Vec::new();
		for (i, ft) in jsv::items(bf.get("feet")).iter().enumerate() {
			let mut to = 0.0;
			if jsv::truthy(&m) {
				let p = m.get("prop");
				let (a, c) = (jsv::vec3(ft.get("a")), jsv::vec3(p.get("c")));
				let (x, z) = (a[0] - c[0], a[2] - c[2]);
				let turn = jsv::num(p.get("turn"));
				let (cs, sn) = (cos(turn), sin(turn));
				let y = top_under(p.get("parts"), x * cs - z * sn, x * sn + z * cs, &jsv::n(lift[i] - c[1] + STEP))?;
				to = match y {
					None => 0.0,
					Some(y) => c[1] + y,
				};
			}
			lift[i] = step(lift[i], to);
			if jsv::truthy(&jsv::n(lift[i])) {
				let a = jsv::vec3(ft.get("a"));
				let floor = ft.get("floor");
				feet.push(jsv::spread(ft, vec![("a", jsv::v3([a[0], a[1] + lift[i], a[2]])), ("floor", jsv::n(if floor.is_nullish() { 0.0 } else { jsv::num(floor) } + lift[i]))]));
			} else {
				feet.push(ft.clone());
			}
		}
		let target = if jsv::truthy(&m) && !jsv::truthy(m.get("seated")) { max_of(&lift) } else { 0.0 };
		up = step(up, target);
		if jsv::truthy(&jsv::n(lift[0])) || jsv::truthy(&jsv::n(lift[1])) || jsv::truthy(&jsv::n(up)) {
			let p = jsv::vec3(bf.get("p"));
			let nb = jsv::spread(bf, vec![("p", jsv::v3([p[0], p[1] + up, p[2]])), ("feet", jsv::arr(feet))]);
			jsv::set_at(out, f, nb);
			for (list, v) in [(&mut d_up, up), (&mut d_l, lift[0]), (&mut d_r, lift[1])] {
				while list.len() < f {
					list.push(JsVal::Null);
				}
				list.push(jsv::n(v));
			}
		}
	}
	Ok(jsv::obj(vec![("up", jsv::arr(d_up)), ("feet", jsv::arr(vec![jsv::arr(d_l), jsv::arr(d_r)]))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("partBoxes", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let result_ = part_boxes(&p);
	call.done(result_)
	}),
	("partOf", |call: &mut Call| {
	let mut boxes: JsVal = call.arg(0);
	let name = call.args.get(1).cloned().unwrap_or_default();
	let prop_id = call.args.get(2).cloned().unwrap_or_default();
	let where_ = jsv::text(call.args.get(3).unwrap_or(&JsVal::Undef));
	let result_ = part_of_js(&boxes, &name, &prop_id, &where_);
	call.done(result_)
	}),
	("resolveParts", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut def: Def = call.arg(1);
	let result_ = resolve_parts(&spec, &def);
	call.done(result_)
	}),
	("spanAt", |call: &mut Call| {
	let mut b: JsVal = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let result_ = span_at(&b, x, z);
	call.done(result_)
	}),
	("standOnParts", |call: &mut Call| {
	let mut out: JsVal = call.arg(0);
	let mut marks: JsVal = call.arg(1);
	let result_ = stand_on_parts(&mut out, &marks);
	call.put(0, &out);
	call.done(result_)
	}),
	("topAt", |call: &mut Call| {
	let mut b: JsVal = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let result_ = top_at(&b, x, z);
	call.done(result_)
	}),
	("topUnder", |call: &mut Call| {
	let mut boxes: JsVal = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let mut most: JsVal = call.arg(3);
	let result_ = top_under(&boxes, x, z, &most);
	call.done(result_)
	}),
	]
}
