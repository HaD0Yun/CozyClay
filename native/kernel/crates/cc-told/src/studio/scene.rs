//! src/lowvis/studio/scene.js (228 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_scene
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): POINT.
#![allow(clippy::all)]
#[path = "jsx.rs"]
pub mod jsx;
#[path = "told_compile_local.rs"]
pub mod local;

use super::line_objects::studio_lines_of;
use super::scene_pick::{choose_of, Candidate, Namer};
use super::take::TRACK_RIG;
use cc_motion::math::{cos, q_rotate, sin};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use jsx::*;

const SOLID: [&str; 7] = ["cube", "sphere", "capsule", "cylinder", "cone", "sculpt", "mesh"];
const MAX_PROPS: f64 = 40.0;
const RAD: f64 = std::f64::consts::PI / 180.0;
const FLAT: f64 = 0.03;
/// The side of the box a point object is drawn as in the motion writer's sheets, in metres.
pub const POINT: f64 = 0.02;
fn r3(v: f64) -> f64 {
	round(v * 1000.0) / 1000.0
}
/// String(x).trim() as JS trims (white space and line terminators, the BOM too).
pub fn js_trim(t: &str) -> &str {
	t.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}
/// name.trim().replace(/[^A-Za-z0-9_]+/g, "_").replace(/^_+|_+$/g, "").
pub fn word_of(name: &str) -> String {
	let mut out = String::new();
	let mut run = false;
	for ch in js_trim(name).chars() {
		if ch.is_ascii_alphanumeric() || ch == '_' {
			out.push(ch);
			run = false;
		} else if !run {
			out.push('_');
			run = true;
		}
	}
	out.trim_matches('_').to_string()
}
/// idFor(name, taken, fallback, own).
fn id_for(name: &JsVal, taken: &mut Vec<String>, fallback: &str, own: Option<String>) -> String {
	let base = match own {
		Some(o) => o,
		None => {
			let w = word_of(&if name.is_nullish() { String::new() } else { js_string(name) });
			if w.is_empty() { fallback.to_string() } else { w }
		}
	};
	let mut id = base.clone();
	let mut k = 2;
	while taken.contains(&id) {
		id = format!("{base}_{k}");
		k += 1;
	}
	taken.push(id.clone());
	id
}
fn kind_label(row: &JsVal) -> String {
	match row.get("renderer").str() {
		Some("effect") => format!("effect {}", or(row.get("effect").get("preset"), &s("smoke")).str().map(String::from).unwrap_or_else(|| js_string(row.get("effect").get("preset")))),
		Some("light") => format!("{} light", if row.get("light").get("type").is_nullish() { "point".to_string() } else { js_string(row.get("light").get("type")) }),
		_ => js_string(row.get("renderer")),
	}
}
/// kindOf(row, rows): what a point object is, in words.
pub fn kind_of(row: &JsVal, rows: &[JsVal]) -> String {
	match row.get("renderer").str() {
		Some("effect") | Some("light") => return kind_label(row),
		_ => {}
	}
	let parts: Vec<String> = rows.iter().filter(|o| same_json_key(o.get("parent"), row.get("id")) && !truthy(o.get("hidden"))).map(kind_label).collect();
	if !parts.is_empty() {
		format!("group of {}", parts.join(", "))
	} else if row.get("renderer").is_nullish() {
		"object".into()
	} else {
		js_string(row.get("renderer"))
	}
}
fn same_json_key(x: &JsVal, y: &JsVal) -> bool {
	!x.is_nullish() && super::attach::same_key(x, y)
}

/// takeMoved(describe): what the installed takes move and keep.
pub struct Moved {
	pub objects: Vec<String>,
	pub as_: Vec<(JsVal, String)>,
	pub props: Vec<String>,
	pub lines: Vec<(String, JsVal)>,
	pub ties: Vec<(String, String)>,
	pub kept: Vec<(String, JsVal)>,
}
impl Moved {
	pub fn has(&self, id: &JsVal) -> bool {
		id.str().is_some_and(|x| self.objects.iter().any(|o| o == x))
	}
	fn kept_of(&self, id: &str) -> Option<&JsVal> {
		self.kept.iter().find(|(k, _)| k == id).map(|(_, v)| v)
	}
}
fn take_moved(describe: &JsVal) -> Moved {
	let doc = describe.get("document");
	let open = if is_arr(doc.get("scenes")) { arr(doc.get("scenes")).iter().find(|sc| super::attach::same_key(sc.get("id"), doc.get("activeSceneId"))).cloned() } else { None };
	let mut ids = Moved { objects: vec![], as_: vec![], props: vec![], lines: vec![], ties: vec![], kept: vec![] };
	let staged: Vec<JsVal> = open.as_ref().map(|o| o.get("stage").get("characters")).filter(|v| is_arr(v)).map(|v| arr(v).to_vec()).unwrap_or_default();
	let listed: Vec<JsVal> = staged.iter().map(|r| r.get("id").clone()).collect();
	let more: Vec<JsVal> = arr(describe.get("characters")).iter().filter(|r| !listed.iter().any(|l| super::attach::same_key(l, r.get("id")))).cloned().collect();
	for row in staged.iter().chain(more.iter()) {
		let objects = row.get("motionTake").get("spec").get("raw").get("objects");
		if plain(objects) {
			for k in keys(objects) {
				if !ids.objects.contains(&k) {
					ids.objects.push(k);
				}
			}
		}
		let kept = row.get("motionTake").get("spec").get("lowvis");
		if let Some(as_) = kept.get("as").str().filter(|x| !x.is_empty()) {
			match ids.as_.iter_mut().find(|(k, _)| super::attach::same_key(k, row.get("id"))) {
				Some(e) => e.1 = as_.to_string(),
				None => ids.as_.push((row.get("id").clone(), as_.to_string())),
			}
		}
		if truthy(kept.get("ties")) && matches!(kept.get("ties"), JsVal::Obj(_) | JsVal::Arr(_)) {
			for (prop, studio_id) in entries(kept.get("ties")) {
				if let Some(sid) = studio_id.str() {
					if !ids.ties.iter().any(|(k, _)| k == sid) {
						ids.ties.push((sid.to_string(), prop));
					}
				}
			}
		}
		let props = kept.get("scene").get("props");
		if is_arr(props) {
			for prop in arr(props) {
				if let Some(pid) = prop.get("id").str() {
					if !ids.props.iter().any(|x| x == pid) {
						ids.props.push(pid.to_string());
					}
					match ids.kept.iter_mut().find(|(k, _)| k == pid) {
						Some(e) => e.1 = prop.clone(),
						None => ids.kept.push((pid.to_string(), prop.clone())),
					}
					if truthy(prop.get("line")) && is_fin(prop.get("line").get("length")) && is_fin(prop.get("line").get("thick")) {
						match ids.lines.iter_mut().find(|(k, _)| k == pid) {
							Some(e) => e.1 = prop.clone(),
							None => ids.lines.push((pid.to_string(), prop.clone())),
						}
					}
				}
			}
		}
	}
	ids
}
/// The record's own turn as a quaternion (6 decimals).
pub fn quat_of(row: &JsVal) -> [f64; 4] {
	let h = [fin(row.get("rotX"), 0.0), fin(row.get("rot"), 0.0), fin(row.get("rotZ"), 0.0)].map(|v| v * RAD / 2.0);
	let (cx, cy, cz) = (cos(h[0]), cos(h[1]), cos(h[2]));
	let (sx, sy, sz) = (sin(h[0]), sin(h[1]), sin(h[2]));
	[sx * cy * cz + cx * sy * sz, cx * sy * cz - sx * cy * sz, cx * cy * sz + sx * sy * cz, cx * cy * cz - sx * sy * sz].map(|v| round(v * 1e6) / 1e6)
}
fn why_not(row: &JsVal) -> Option<String> {
	let model = row.get("model");
	if model.str() == Some("proxy-figure") {
		return Some("capsule figure".into());
	}
	if model.str() != Some(TRACK_RIG) && model.str() != Some("y-bot-tpose") {
		let m = if model.is_nullish() { String::new() } else { js_string(model) };
		return Some(if m.starts_with("rig-") { "imported rig".into() } else { format!("model {}", if model.is_nullish() { "unknown".into() } else { js_string(model) }) });
	}
	None
}
fn why_scale(row: &JsVal) -> Option<String> {
	let sc = fin(row.get("scale"), 1.0);
	if (sc - 1.0).abs() > 1e-6 { Some(format!("scale {}", ns(r3(sc)))) } else { None }
}

/// `studioScene(describe, { turn, tops, body, kinds, want, given })`.
pub fn studio_scene(describe: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	let turn = truthy(arg1.get("turn"));
	let tops = truthy(arg1.get("tops"));
	let body = truthy(arg1.get("body"));
	let kinds = truthy(arg1.get("kinds"));
	let want = arg1.get("want");
	let given = arg1.get("given");
	let given_has = |id: &JsVal| arr(given).iter().any(|g| super::attach::same_key(g, id));
	let mut taken: Vec<String> = Vec::new();
	let mut ids = Ob::new().with("characters", o(vec![])).with("props", o(vec![])).with("switch", a(vec![]));
	let mut id_chars = Ob::new();
	let mut id_props = Ob::new();
	let mut switch: Vec<JsVal> = Vec::new();
	let mut bodies: Option<Ob> = None;
	let mut shapes: Option<Ob> = None;
	let mut unmeasured: Option<Vec<JsVal>> = None;
	let (mut characters, mut props, mut others, mut attached): (Vec<JsVal>, Vec<JsVal>, Vec<JsVal>, Vec<JsVal>) = (vec![], vec![], vec![], vec![]);
	let moved = take_moved(describe);
	let mut tied: Vec<(JsVal, String)> = Vec::new();
	let mut tied_ids: Vec<String> = Vec::new();
	let named = |row: &JsVal, fallback: &str, taken: &mut Vec<String>, tied: &Vec<(JsVal, String)>, tied_ids: &Vec<String>| -> String {
		if let Some((_, p)) = tied.iter().find(|(k, _)| super::attach::same_key(k, row.get("id"))) {
			return p.clone();
		}
		let own = row.get("name").str().filter(|nm| moved.props.iter().any(|x| x == nm) && !tied_ids.iter().any(|x| x == nm)).map(String::from);
		id_for(row.get("name"), taken, fallback, own)
	};
	// order of the ids object's fields: characters, props, switch, then as they come
	let mut order: Vec<&str> = Vec::new();
	for row in arr(describe.get("characters")) {
		if row.is_nullish() || truthy(row.get("hidden")) {
			continue;
		}
		let why = why_not(row).or_else(|| if body { None } else { why_scale(row) });
		if let Some(w) = why {
			others.push(o(vec![("id", s(js_string(row.get("id")))), ("why", s(w))]));
			continue;
		}
		let own = moved.as_.iter().find(|(k, _)| super::attach::same_key(k, row.get("id"))).map(|(_, v)| v.clone());
		let base = js_string(row.get("id"));
		let stripped = base.strip_prefix("lowvis-").unwrap_or(&base).to_string();
		let id = id_for(&s(stripped), &mut taken, "person", own);
		id_chars.set(&id, row.get("id").clone());
		if row.get("model").str() != Some(TRACK_RIG) {
			switch.push(row.get("id").clone());
		}
		let scale = fin(row.get("scale"), 1.0);
		let tint = row.get("tint").str().map(String::from);
		if body {
			if bodies.is_none() {
				order.push("bodies");
			}
			bodies.get_or_insert_with(Ob::new).set(&js_string(row.get("id")), o(vec![("scale", n(scale)), ("tint", tint.clone().map(s).unwrap_or(NULL))]));
		}
		let mut c = Ob::new().with("id", s(id.clone())).with("at", nums(&[r3(fin(row.get("x"), 0.0)), r3(fin(row.get("z"), 0.0))])).with("heading", n(r3(fin(row.get("rot"), 0.0))));
		if body && scale != 1.0 {
			c.set("scale", n(scale));
		}
		if body && tint.as_ref().is_some_and(|t| !t.is_empty()) {
			c.set("tint", s(tint.clone().unwrap()));
		}
		characters.push(c.done());
	}
	let all: Vec<JsVal> = arr(describe.get("objects")).to_vec();
	let line_find = |id: &str| moved.lines.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone());
	let (line_props, line_ids, line_rows) = studio_lines_of(&all, &line_find);
	let rows: Vec<JsVal> = all.iter().enumerate().filter(|(i, _)| !line_rows.contains(i)).map(|(_, r)| r.clone()).collect();
	let parents: Vec<JsVal> = rows.iter().map(|r| r.get("parent").clone()).filter(truthy).collect();
	for p in &line_props {
		let id = js_string(p.get("id"));
		if !taken.contains(&id) {
			taken.push(id);
		}
	}
	let has_lines = !line_props.is_empty();
	if has_lines {
		order.push("lines");
	}
	let mut studio_ids = Ob::new();
	let mut leaning: Vec<JsVal> = Vec::new();
	let sides = |row: &JsVal| [fin(row.get("footprint").get("width"), 1.0) * fin(row.get("scaleX"), 1.0), fin(row.get("height"), 1.0) * fin(row.get("scaleY"), 1.0), fin(row.get("footprint").get("depth"), 1.0) * fin(row.get("scaleZ"), 1.0)];
	for row in &rows {
		if row.is_nullish() {
			continue;
		}
		let Some(prop) = row.get("id").str().and_then(|id| moved.ties.iter().find(|(k, _)| k == id)).map(|(_, p)| p.clone()) else { continue };
		if prop.is_empty() || taken.contains(&prop) || tied_ids.contains(&prop) {
			continue;
		}
		let was = moved.kept_of(&prop);
		let mut bx = sides(row);
		bx.sort_by(|x, y| super::scene_pick::cmp_num(x - y));
		let fits = if bx[2] == 0.0 {
			was.is_some_and(|w| truthy(w.get("kind")) && js_string(w.get("kind")) == kind_of(row, &rows))
		} else {
			was.is_some_and(|w| {
				if !is_arr(w.get("size")) || truthy(w.get("kind")) || !(bx[0] > 0.0) {
					return false;
				}
				let mut sz = fl(w.get("size"));
				sz.sort_by(|x, y| super::scene_pick::cmp_num(x - y));
				sz.iter().enumerate().all(|(k, v)| (v - bx.get(k).copied().unwrap_or(f64::NAN)).abs() <= 0.01)
			})
		};
		let name_s = row.get("name").str();
		if row.get("made").get("prop").str() == Some(prop.as_str()) || name_s == Some(prop.as_str()) || id_for(row.get("name"), &mut Vec::new(), "", None) == prop || fits {
			tied.push((row.get("id").clone(), prop.clone()));
			tied_ids.push(prop);
		}
	}
	for p in &tied_ids {
		if !taken.contains(p) {
			taken.push(p.clone());
		}
	}
	let who = |row: &JsVal, id_chars: &Ob| -> Option<String> { id_chars.0.iter().find(|(_, sid)| super::attach::same_key(sid, row.get("attach").get("characterId"))).map(|(k, _)| k.clone()) };
	let mut candidates_idx: Vec<(usize, &str, usize)> = Vec::new();
	let mut told: Vec<Option<String>> = vec![None; rows.len()];
	let mut late: Vec<(usize, &str)> = Vec::new();
	let (mut solids, mut added) = (0.0, 0.0);
	for (index, row) in rows.iter().enumerate() {
		if row.is_nullish() || truthy(row.get("hidden")) {
			continue;
		}
		let [w, h, d] = sides(row);
		let point = w == 0.0 && h == 0.0 && d == 0.0;
		let ours = moved.has(row.get("id"));
		if truthy(row.get("attach")) {
			if who(row, &id_chars).is_some() {
				told[index] = Some(named(row, "object", &mut taken, &tied, &tied_ids));
			}
			continue;
		}
		if kinds && point && !truthy(row.get("parent")) {
			candidates_idx.push((index, "added", index));
			let ok = added < MAX_PROPS;
			added += 1.0;
			if ok || ours {
				told[index] = Some(named(row, "object", &mut taken, &tied, &tied_ids));
			} else {
				late.push((index, "object"));
			}
			continue;
		}
		if !row.get("renderer").str().is_some_and(|r| SOLID.contains(&r)) {
			continue;
		}
		let plain = !(fin(row.get("rotX"), 0.0) != 0.0 || fin(row.get("rotZ"), 0.0) != 0.0) && (h >= FLAT || (kinds && h > 0.0 && w < FLAT && d < FLAT && w > 0.0 && d > 0.0));
		if plain {
			candidates_idx.push((index, if h < FLAT { "added" } else { "solid" }, index));
		}
		let within = plain && {
			let c = if h < FLAT { &mut added } else { &mut solids };
			let ok = *c < MAX_PROPS;
			*c += 1.0;
			ok
		};
		if within || (ours && w > 0.0 && h > 0.0 && d > 0.0) {
			told[index] = Some(named(row, "prop", &mut taken, &tied, &tied_ids));
		} else if plain {
			late.push((index, "prop"));
		}
	}
	for (index, fallback) in late {
		told[index] = Some(named(&rows[index], fallback, &mut taken, &tied, &tied_ids));
	}
	let says = Namer::new(want);
	let char_at: Vec<[f64; 2]> = characters.iter().map(|c| { let v = fl(c.get("at")); [v[0], v[1]] }).collect();
	let candidates: Vec<Candidate> = candidates_idx.iter().map(|(i, cls, index)| Candidate { row: &rows[*i], cls: cls.to_string(), index: *index as f64 }).collect();
	let mut first = |row: &JsVal| -> bool {
		let i = rows.iter().position(|r| std::ptr::eq(r, row)).unwrap();
		let t = told[i].clone().map(s).unwrap_or(U);
		moved.has(row.get("id")) || given_has(row.get("id")) || t.str().is_some_and(|x| moved.props.iter().any(|p| p == x)) || says.says(row.get("id")) || says.says(&t) || says.says(row.get("name")) || says.says_str(&id_for(row.get("name"), &mut Vec::new(), "", None))
	};
	let chosen_c = choose_of(&candidates, &mut first, &char_at, MAX_PROPS);
	let chosen: Vec<usize> = chosen_c.iter().map(|&c| candidates_idx[c].0).collect();
	let mut left: Vec<(String, JsVal)> = Vec::new();
	for (index, row) in rows.iter().enumerate() {
		if row.is_nullish() {
			continue;
		}
		let Some(id) = told[index].clone() else { continue };
		let [w, h, d] = sides(row);
		let point = w == 0.0 && h == 0.0 && d == 0.0;
		let group = parents.iter().any(|p| super::attach::same_key(p, row.get("id")));
		let ours = moved.has(row.get("id"));
		if truthy(row.get("attach")) {
			let what = if point { o(vec![("kind", s(kind_of(row, &rows)))]) } else { o(vec![("size", if row.get("renderer").str() == Some("sphere") { nums(&[r3(w), r3(w), r3(w)]) } else { nums(&[r3(w), r3(h), r3(d)]) })]) };
			let mut e = Ob::new().with("id", row.get("id").clone()).with("x", n(fin(row.get("x"), 0.0))).with("y", n(fin(row.get("y"), 0.0))).with("z", n(fin(row.get("z"), 0.0))).with("rot", n(fin(row.get("rot"), 0.0))).with("attach", Ob::new().spread(row.get("attach")).done()).with("quat", nums(&quat_of(row)));
			if point {
				e = e.with("point", b(true)).spread(&what);
			}
			if group {
				e.set("group", b(true));
			}
			id_props.set(&id, e.done());
			let bone = if row.get("attach").get("bone").is_nullish() { s("root") } else { row.get("attach").get("bone").clone() };
			attached.push(Ob::new().with("id", s(id.clone())).with("on", who(row, &id_chars).map(s).unwrap_or(U)).with("bone", bone).spread(&what).done());
			studio_ids.set(&id, row.get("id").clone());
			continue;
		}
		if !chosen.contains(&index) && !(ours && (point || (w > 0.0 && h > 0.0 && d > 0.0))) {
			left.push((id, row.get("id").clone()));
			continue;
		}
		if point {
			let kind = kind_of(row, &rows);
			let mut e = Ob::new().with("id", row.get("id").clone()).with("x", n(fin(row.get("x"), 0.0))).with("y", n(fin(row.get("y"), 0.0))).with("z", n(fin(row.get("z"), 0.0))).with("rot", n(fin(row.get("rot"), 0.0))).with("point", b(true)).with("kind", s(kind.clone())).with("quat", nums(&quat_of(row)));
			if group {
				e.set("group", b(true));
			}
			id_props.set(&id, e.done());
			props.push(o(vec![("id", s(id.clone())), ("size", nums(&[POINT, POINT, POINT])), ("at", nums(&[r3(fin(row.get("x"), 0.0)), r3(fin(row.get("y"), 0.0)), r3(fin(row.get("z"), 0.0))])), ("kind", s(kind)), ("hollow", b(true))]));
			if ours {
				studio_ids.set(&id, row.get("id").clone());
			}
			continue;
		}
		let tilted = fin(row.get("rotX"), 0.0) != 0.0 || fin(row.get("rotZ"), 0.0) != 0.0;
		let rot = fin(row.get("rot"), 0.0);
		let cs = cos(rot * RAD).abs();
		let sn = sin(rot * RAD).abs();
		let side = |v: f64| if ours { max2(0.001, r3(v)) } else { r3(v) };
		let xyz = [fin(row.get("x"), 0.0), fin(row.get("y"), 0.0), fin(row.get("z"), 0.0)];
		let centre: [f64; 3] = if tilted { let t = q_rotate(quat_of(row), [0.0, h / 2.0, 0.0]); std::array::from_fn(|k| t[k] + xyz[k]) } else { [xyz[0], xyz[1] + h / 2.0, xyz[2]] };
		let mut e = Ob::new().with("id", row.get("id").clone());
		if tilted {
			e = e.with("x", n(centre[0])).with("y", n(centre[1] - h / 2.0)).with("z", n(centre[2]));
		} else {
			e = e.with("x", n(xyz[0])).with("y", n(xyz[1])).with("z", n(xyz[2]));
		}
		e.set("rot", n(rot));
		if group {
			e.set("group", b(true));
		}
		id_props.set(&id, e.done());
		if ours {
			studio_ids.set(&id, row.get("id").clone());
		}
		if tilted {
			leaning.push(s(id.clone()));
		}
		let sphere = row.get("renderer").str() == Some("sphere");
		let own = turn && !sphere;
		let yaw = r3(rot);
		let size = if sphere { [side(w), side(w), side(w)] } else if own { [side(w), side(h), side(d)] } else { [side(w * cs + d * sn), side(h), side(w * sn + d * cs)] };
		let mut pr = Ob::new().with("id", s(id.clone())).with("size", nums(&size)).with("at", nums(&centre.map(r3)));
		if own && yaw != 0.0 && !yaw.is_nan() {
			pr.set("turn", n(yaw));
		}
		if sphere {
			pr.set("shape", s("sphere"));
		}
		if let Some(k) = moved.kept_of(&id) {
			if is_fin(k.get("mass")) && k.get("mass").num().unwrap() > 0.0 {
				pr.set("mass", k.get("mass").clone());
			}
		}
		let drawn = if tops { local::x_prop_parts(row.get("parts"), size, own || sphere, rot) } else { NULL };
		if !drawn.is_nullish() {
			pr.set("parts", drawn.get("centre").clone());
			if shapes.is_none() {
				order.push("shapes");
			}
			shapes.get_or_insert_with(Ob::new).set(&id, o(vec![("h", n(size[1])), ("parts", drawn.get("base").clone())]));
		} else if tops && arr(row.get("parts")).is_empty() {
			if unmeasured.is_none() {
				order.push("unmeasured");
			}
			unmeasured.get_or_insert_with(Vec::new).push(s(id.clone()));
		}
		props.push(pr.done());
	}
	props.extend(line_props);
	if !left.is_empty() {
		order.push("left");
	}
	ids.set("characters", id_chars.done()).set("props", id_props.done()).set("switch", a(switch));
	for k in order {
		match k {
			"bodies" => ids.set("bodies", bodies.take().unwrap().done()),
			"lines" => ids.set("lines", line_ids.clone()),
			"shapes" => ids.set("shapes", shapes.take().unwrap().done()),
			"unmeasured" => ids.set("unmeasured", a(unmeasured.take().unwrap())),
			"left" => ids.set("left", a(left.iter().map(|(id, st)| o(vec![("id", s(id.clone())), ("studio", st.clone())])).collect())),
			_ => &mut ids,
		};
	}
	let mut scene = Ob::new().with("characters", a(characters)).with("props", a(props)).with("others", a(others));
	if !left.is_empty() {
		scene.set("left", a(left.iter().map(|(id, _)| s(id.clone())).collect()));
	}
	if !attached.is_empty() {
		scene.set("attached", a(attached));
	}
	if !studio_ids.0.is_empty() {
		scene.set("studioIds", studio_ids.done());
	}
	if !leaning.is_empty() {
		scene.set("tilted", a(leaning));
	}
	Ok(o(vec![("scene", scene.done()), ("ids", ids.done())]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("studioScene", |call: &mut Call| {
		let describe: JsVal = call.arg(0);
		let arg1: JsVal = call.arg(1);
		let result_ = studio_scene(&describe, &arg1);
		call.done(result_)
	})]
}
