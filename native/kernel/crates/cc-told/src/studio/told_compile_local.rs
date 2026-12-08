//! What this lane calls of the other told lane (told-compile: studio/figure.js, studio/parts.js, pi/placed.mjs
//! hasMissingLine, pi/prompt.mjs OFF, pi/shapes.mjs sceneShapes), each called through `jsx::other_lane`: that lane's port
//! once it is in, and until then the same JS ported here, so this lane's whole oracle runs before that lane lands. Remove
//! this file once told-compile's ports pass their traces (PORT-told.md "Interface needs", told-answer). Declared from
//! studio/scene.rs: `crate::studio::scene::local`.
use super::jsx::*;
use cc_motion::math::{q_axis_angle, q_mul, q_rotate};
use cc_motion::types::Res;

const LOOK_RIG: &str = "x-bot-tpose";
const RAD: f64 = std::f64::consts::PI / 180.0;

fn env_of(env: &JsVal) -> JsVal {
	if env.is_nullish() {
		process_env()
	} else {
		env.clone()
	}
}
/// The process environment as the JS reads `process.env` (only the names the ported code reads).
pub fn process_env() -> JsVal {
	let mut ob = Ob::new();
	for k in ["COZYCLAY_FIGURE", "COZYCLAY_MOTION_ENGINE", "COZYCLAY_MOTION_OFF", "COZYCLAY_MOTION_MODEL", "COZYCLAY_MOTION_EFFORT", "COZYCLAY_MOTION_DIRECT"] {
		if let Ok(v) = std::env::var(k) {
			ob.set(k, s(v));
		}
	}
	ob.done()
}

// ---- studio/figure.js ----
pub fn old_motion_engine(env: &JsVal) -> bool {
	env.get("COZYCLAY_MOTION_ENGINE").str() == Some("old")
}
fn launch_value(env: &JsVal) -> String {
	let named = env.get("COZYCLAY_FIGURE").str().map(|t| t.trim().to_string()).unwrap_or_default();
	if !named.is_empty() {
		named
	} else if old_motion_engine(env) {
		"block".into()
	} else {
		String::new()
	}
}
fn launch_look(value: &str) -> Option<String> {
	let name = value.trim();
	if name.is_empty() {
		Some("cube".into())
	} else if name == "block" {
		None
	} else {
		Some(name.into())
	}
}
/// figureOf(env): the look, or None for the block look.
pub fn figure_of(env: &JsVal) -> Option<String> {
	launch_look(&launch_value(&env_of(env)))
}
/// LAUNCHED: the look of the process environment the module was loaded in.
pub fn launched() -> Option<String> {
	figure_of(&process_env())
}
pub fn look_body(look: Option<&str>) -> f64 {
	if look == Some("cube") {
		0.943
	} else {
		1.0
	}
}
pub fn body_scale(character: &JsVal, look: Option<&str>) -> f64 {
	fin(character.get("scale"), 1.0) * if character.get("model").str() == Some(LOOK_RIG) { look_body(look) } else { 1.0 }
}
pub fn scale_of(size: f64, body: f64) -> f64 {
	if body == 1.0 {
		size
	} else {
		round(size / body * 1e6) / 1e6
	}
}
pub fn look_clash(read: &JsVal, env: &JsVal) -> Option<String> {
	let drawn = read.get("figure");
	let own = figure_of(env).unwrap_or_else(|| "block".into());
	match drawn.str() {
		Some(d) if d != own => Some(format!("The Studio page draws rig characters in the look \"{d}\" and this Studio was started for the look \"{own}\": a motion is built for the body and the drawn parts of one look, so none was made. Open the page again from this Studio without ?figure= in its address, or start the Studio with COZYCLAY_FIGURE={d}.")),
		_ => None,
	}
}
pub fn scale_room(min: f64, max: f64, model: &JsVal, look: Option<&str>) -> (f64, f64) {
	if model.str() != Some(LOOK_RIG) {
		return (min, max);
	}
	(min, max2(max, max * max_of(&[1.0, 0.943]) / look_body(look)))
}

// ---- studio/parts.js ----
pub const MAX_PARTS: usize = 16;
const NAMES: usize = 6;
const SEEDS: usize = 64;
fn r3(v: f64) -> f64 {
	round(v * 1000.0) / 1000.0
}
fn r1(v: f64) -> f64 {
	round(v * 10.0) / 10.0
}
fn quat_of(t: Option<[f64; 3]>) -> [f64; 4] {
	match t {
		Some(t) => q_mul(q_mul(q_axis_angle([1.0, 0.0, 0.0], t[0] * RAD), q_axis_angle([0.0, 1.0, 0.0], t[1] * RAD)), q_axis_angle([0.0, 0.0, 1.0], t[2] * RAD)),
		None => [0.0, 0.0, 0.0, 1.0],
	}
}
fn axes(t: Option<[f64; 3]>) -> [[f64; 3]; 3] {
	let q = quat_of(t);
	[q_rotate(q, [1.0, 0.0, 0.0]), q_rotate(q, [0.0, 1.0, 0.0]), q_rotate(q, [0.0, 0.0, 1.0])]
}
#[derive(Clone, Debug)]
struct Part {
	name: String,
	names: Vec<String>,
	at: [f64; 3],
	size: [f64; 3],
	turn: Option<[f64; 3]>,
	bx: [[f64; 3]; 2],
}
fn v3(v: &JsVal) -> [f64; 3] {
	let x = fl(v);
	[x.first().copied().unwrap_or(f64::NAN), x.get(1).copied().unwrap_or(f64::NAN), x.get(2).copied().unwrap_or(f64::NAN)]
}
fn turn_of(v: &JsVal) -> Option<[f64; 3]> {
	if truthy(v) {
		Some(v3(v))
	} else {
		None
	}
}
fn bounds(at: [f64; 3], size: [f64; 3], turn: Option<[f64; 3]>) -> [[f64; 3]; 2] {
	let ax = axes(turn);
	let half = size.map(|v| v / 2.0);
	let r: [f64; 3] = std::array::from_fn(|k| half.iter().enumerate().fold(0.0, |sum, (nn, h)| sum + h * ax[nn][k].abs()));
	[std::array::from_fn(|k| at[k] - r[k]), std::array::from_fn(|k| at[k] + r[k])]
}
fn volume(bx: &[[f64; 3]; 2]) -> f64 {
	(bx[1][0] - bx[0][0]) * (bx[1][1] - bx[0][1]) * (bx[1][2] - bx[0][2])
}
/// mergeParts(parts, max).
pub fn merge_parts(parts: &JsVal, max: usize) -> JsVal {
	let mut list: Vec<Part> = arr(parts)
		.iter()
		.map(|p| {
			let name = js_string(p.get("name"));
			let (at, mut size, mut turn) = (v3(p.get("at")), v3(p.get("size")), turn_of(p.get("turn")));
			// squared
			if turn.is_some() {
				let ax = axes(turn);
				if ax.iter().all(|a| a.iter().all(|v| v.abs() < 0.02 || (v.abs() - 1.0).abs() < 0.02)) {
					let bx = bounds(at, size, turn);
					size = std::array::from_fn(|k| bx[1][k] - bx[0][k]);
					turn = None;
				}
			}
			Part { name: name.clone(), names: vec![name], at, size, turn, bx: bounds(at, size, turn) }
		})
		.collect();
	let grown = |x: &[[f64; 3]; 2], y: &[[f64; 3]; 2]| {
		let mut v = 1.0;
		for k in 0..3 {
			v *= max2(x[1][k], y[1][k]) - min2(x[0][k], y[0][k]);
		}
		v - volume(x) - volume(y)
	};
	let both = |x: &Part, y: &Part| {
		let lo: [f64; 3] = std::array::from_fn(|k| min2(x.bx[0][k], y.bx[0][k]));
		let hi: [f64; 3] = std::array::from_fn(|k| max2(x.bx[1][k], y.bx[1][k]));
		Part { name: String::new(), names: [x.names.clone(), y.names.clone()].concat(), at: std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0), size: std::array::from_fn(|k| hi[k] - lo[k]), turn: None, bx: [lo, hi] }
	};
	if list.len() > SEEDS {
		let mut by_size = list.clone();
		by_size.sort_by(|x, y| volume(&y.bx).partial_cmp(&volume(&x.bx)).unwrap_or(std::cmp::Ordering::Equal));
		let mut seeds: Vec<Part> = by_size[..SEEDS].to_vec();
		for p in &by_size[SEEDS..] {
			let mut k = 0;
			for i in 1..SEEDS {
				if grown(&seeds[i].bx, &p.bx) < grown(&seeds[k].bx, &p.bx) {
					k = i;
				}
			}
			seeds[k] = both(&seeds[k], p);
		}
		list = seeds;
	}
	while list.len() > max {
		let mut best: Option<(usize, usize, f64)> = None;
		for i in 0..list.len() {
			for j in i + 1..list.len() {
				let cost = grown(&list[i].bx, &list[j].bx);
				if best.is_none_or(|b| cost < b.2) {
					best = Some((i, j, cost));
				}
			}
		}
		let (i, j, _) = best.unwrap();
		let merged = both(&list[i], &list[j]);
		list = list.into_iter().enumerate().filter(|(k, _)| *k != i && *k != j).map(|(_, p)| p).collect();
		list.push(merged);
	}
	let name_of = |names: &[String]| if names.len() > NAMES + 1 { format!("{}+{} more", names[..NAMES].join("+"), names.len() - NAMES) } else { names.join("+") };
	a(list
		.iter()
		.map(|p| {
			let _ = &p.name;
			let mut ob = Ob::new().with("name", s(name_of(&p.names))).with("at", nums(&p.at.map(r3))).with("size", nums(&p.size.map(|v| max2(0.001, r3(v)))));
			if let Some(t) = p.turn {
				if t.iter().any(|v| v.abs() >= 0.05) {
					ob.set("turn", nums(&t.map(r1)));
				}
			}
			ob.done()
		})
		.collect())
}
/// atCentre(parts, h).
pub fn at_centre(parts: &JsVal, h: f64) -> JsVal {
	a(arr(parts)
		.iter()
		.map(|p| {
			let at = v3(p.get("at"));
			Ob::new().spread(p).with("at", nums(&[at[0], r3(at[1] - h / 2.0), at[2]])).done()
		})
		.collect())
}
/// propParts(parts, { size, own, yaw }) -> { base, centre } or null.
pub fn prop_parts(parts: &JsVal, size: [f64; 3], own: bool, yaw: f64) -> JsVal {
	if !is_arr(parts) || arr(parts).is_empty() {
		return NULL;
	}
	let quarter = round(yaw / 90.0);
	let turned = !own && (yaw - 90.0 * quarter).abs() > 0.5;
	if turned {
		return NULL;
	}
	let q = q_axis_angle([0.0, 1.0, 0.0], quarter * 90.0 * RAD);
	let level = |p: &JsVal| {
		let bx = bounds(v3(p.get("at")), v3(p.get("size")), turn_of(p.get("turn")));
		let at = q_rotate(q, v3(p.get("at")));
		let r = q_rotate(q, std::array::from_fn(|k| (bx[1][k] - bx[0][k]) / 2.0)).map(f64::abs);
		o(vec![("name", p.get("name").clone()), ("at", nums(&at)), ("size", nums(&r.map(|v| 2.0 * v)))])
	};
	let base = merge_parts(&(if own || quarter == 0.0 { parts.clone() } else { a(arr(parts).iter().map(level).collect()) }), MAX_PARTS);
	let list = arr(&base);
	if list.len() == 1 && !truthy(list[0].get("turn")) {
		let (bs, ba) = (v3(list[0].get("size")), v3(list[0].get("at")));
		if bs.iter().enumerate().all(|(k, v)| (v - size[k]).abs() <= 0.01) && hypot(&[ba[0], ba[1] - size[1] / 2.0, ba[2]]) <= 0.01 {
			return NULL;
		}
	}
	let centre = at_centre(&base, size[1]);
	o(vec![("base", base), ("centre", centre)])
}

// ---- pi/placed.mjs, pi/prompt.mjs, pi/shapes.mjs ----
/// hasMissingLine(text): /^\s*Missing:\s*(.+)$/im.
pub fn has_missing_line(text: &JsVal) -> bool {
	let Some(t) = text.str() else { return false };
	let c: Vec<char> = t.chars().collect();
	let term = |ch: char| matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}');
	let ws = |ch: char| ch.is_whitespace() || ch == '\u{feff}';
	for start in 0..c.len() {
		if start > 0 && !term(c[start - 1]) {
			continue;
		}
		// ^\s* (may cross lines), then "missing:" in any case
		let mut i = start;
		loop {
			if i + 8 <= c.len() && c[i..i + 8].iter().collect::<String>().to_lowercase() == "missing:" {
				let mut j = i + 8;
				while j < c.len() {
					if !ws(c[j]) || !term(c[j]) {
						return true;
					}
					j += 1;
				}
				break;
			}
			if i < c.len() && ws(c[i]) {
				i += 1;
				continue;
			}
			break;
		}
	}
	false
}
/// prompt.mjs OFF.
pub const OFF: [&str; 7] = ["pace", "turn", "tops", "body", "balance", "inside", "kinds"];
/// sceneShapes(scene).
pub fn scene_shapes(scene: &JsVal) -> JsVal {
	let height_of = |p: &JsVal| if p.get("shape").str() == Some("sphere") { p.get("size").get("0").clone() } else { p.get("size").get("1").clone() };
	let mut ob = Ob::new();
	for p in arr(scene.get("props")) {
		let h = height_of(p);
		if is_arr(p.get("parts")) && !arr(p.get("parts")).is_empty() && is_fin(&h) {
			let hv = h.num().unwrap();
			ob.set(&js_string(p.get("id")), o(vec![("h", h.clone()), ("parts", at_centre(p.get("parts"), -hv))]));
		}
	}
	ob.done()
}

// ---- the calls, through jsx::other_lane ----
use crate::studio::{figure as fig, parts as prt};
pub fn x_figure_of(env: &JsVal) -> Option<String> {
	let r = other_lane("studio/figure.figureOf", || fig::figure_of(env), || Ok(figure_of(env).map(s).unwrap_or(NULL)));
	r.ok().and_then(|v| v.str().map(String::from))
}
pub fn x_look_body(look: Option<&str>) -> f64 {
	let lv = look.map(s).unwrap_or(NULL);
	other_lane("studio/figure.lookBody", || fig::look_body(&lv), || Ok(n(look_body(look)))).ok().and_then(|v| v.num()).unwrap_or(1.0)
}
pub fn x_body_scale(character: &JsVal, look: Option<&str>) -> f64 {
	let lv = look.map(s).unwrap_or(NULL);
	other_lane("studio/figure.bodyScale", || fig::body_scale(character, &lv), || Ok(n(body_scale(character, look)))).ok().and_then(|v| v.num()).unwrap_or(f64::NAN)
}
pub fn x_scale_of(size: f64, body: f64) -> f64 {
	other_lane("studio/figure.scaleOf", || fig::scale_of(&n(size), &n(body)), || Ok(n(scale_of(size, body)))).ok().and_then(|v| v.num()).unwrap_or(f64::NAN)
}
/// lookClash has no stub in figure.rs (its trace is told-compile's): the local port is called.
pub fn x_look_clash(read: &JsVal, env: &JsVal) -> Option<String> {
	look_clash(read, env)
}
pub fn x_prop_parts(parts: &JsVal, size: [f64; 3], own: bool, yaw: f64) -> JsVal {
	let opts = o(vec![("size", nums(&size)), ("own", b(own)), ("yaw", n(yaw))]);
	other_lane("studio/parts.propParts", || prt::prop_parts(parts, &opts), || Ok(prop_parts(parts, size, own, yaw))).unwrap_or(NULL)
}
pub fn x_has_missing_line(text: &JsVal) -> bool {
	other_lane("pi/placed.hasMissingLine", || crate::pi::placed::has_missing_line(text), || Ok(b(has_missing_line(text)))).ok().and_then(|v| v.bool()).unwrap_or(false)
}
pub fn x_scene_shapes(scene: &JsVal) -> JsVal {
	other_lane("pi/shapes.sceneShapes", || crate::pi::shapes::scene_shapes(scene), || Ok(scene_shapes(scene))).unwrap_or_else(|_| o(vec![]))
}
