//! bin/agent/motion-fit.mjs (271 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_fit
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Async in the JS (no trace; checked by the whole oracle): installFit.
#![allow(unused_variables, clippy::all)]
use super::human_kernel_install::Hub;
use super::motion_sides::{side_line_of, sides_of_rows, Side};
use crate::studio::attach::{attach_of_with, same_key};
use crate::studio::contacts::{aux_of, contact_line_of, contacts_of_rows, gap_line_of, gaps_of_rows, measured_of, probes_of_rows, Probes, Prop, Row};
use crate::studio::scene::jsx::*;
use crate::studio::scene::local;
use cc_motion::math::{cos, sin};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use std::cell::RefCell;
use std::collections::HashMap;

const PLACE: f64 = 0.01;
const SIZE: f64 = 0.02;
const TURN: f64 = 0.5;
const TOP: f64 = 0.02;
const COVER: f64 = 0.5;
const FLOOR_CELL: f64 = 0.1;
const FOOT: f64 = 0.15;
const RAD: f64 = std::f64::consts::PI / 180.0;
fn r2(v: f64) -> f64 {
	round(v * 100.0) / 100.0
}
fn angle(x: f64, y: f64) -> f64 {
	(rem(rem(x - y, 360.0) + 540.0, 360.0) - 180.0).abs()
}

/// Where the bodies meet one object (touches).
#[derive(Clone)]
pub struct Touch {
	pub name: String,
	pub rows: Vec<Row>,
	pub probes: Probes,
	pub still: bool,
	pub bone: JsVal,
	pub sides: Vec<Side>,
}
#[derive(Clone, Default)]
struct Touches {
	list: Vec<(String, Touch)>,
	sizes: Option<Vec<(String, f64)>>,
}
thread_local! {
	/// The module's Maps (per conversation key), kept for the process as the JS module keeps them.
	static BODIES: RefCell<HashMap<String, Vec<(String, JsVal)>>> = RefCell::new(HashMap::new());
	static BOXES: RefCell<HashMap<String, Vec<(String, JsVal)>>> = RefCell::new(HashMap::new());
	static FLOORS: RefCell<HashMap<String, Vec<[f64; 2]>>> = RefCell::new(HashMap::new());
	static TOUCHES: RefCell<HashMap<String, Touches>> = RefCell::new(HashMap::new());
}

/// rememberBoxes(key, scene, placed, floor, motion: (clip, spec)).
pub fn remember_boxes_v(key: &str, scene: &JsVal, placed: &JsVal, floor: Vec<[f64; 2]>, motion: Option<(&JsVal, &JsVal)>) {
	let mut met: Vec<(String, Touch)> = Vec::new();
	if let Some((clip, spec)) = motion {
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Vec<(String, Touch)> {
			let aux = aux_of(scene, spec, clip).unwrap_or(NULL);
			let look = local::x_figure_of(&NULL);
			let mut out: Vec<(String, Touch)> = Vec::new();
			for (prop, rows) in contacts_of_rows(clip, &aux, look.as_deref()) {
				let id = placed.get(&js_string(&prop));
				let Some(pv) = arr(clip.get("props")).iter().find(|x| same_key(x.get("id"), &prop)) else { continue };
				if truthy(id) {
					let p = Prop::of(pv);
					let bone = attach_of_with(clip, pv, &mut |f| p.frame(f));
					let t = Touch { name: js_string(&prop), probes: probes_of_rows(clip, &prop, &rows, look.as_deref()), still: p.pos.len() <= 3, bone, sides: sides_of_rows(clip, pv, &rows), rows };
					let k = js_string(id);
					match out.iter_mut().find(|(x, _)| *x == k) {
						Some(e) => e.1 = t,
						None => out.push((k, t)),
					}
				}
			}
			out
		}));
		met = r.unwrap_or_default();
	}
	let mut next: Vec<(String, JsVal)> = Vec::new();
	for prop in arr(scene.get("props")) {
		let id = placed.get(&js_string(prop.get("id")));
		if !truthy(id) || !is_arr(prop.get("size")) || !is_arr(prop.get("at")) {
			continue;
		}
		let sphere = prop.get("shape").str() == Some("sphere");
		let sz = fl(prop.get("size"));
		let size = if sphere { vec![sz[0]; 3] } else { sz };
		let at = fl(prop.get("at"));
		let k = js_string(id);
		let mut bx = Ob::new()
			.with("id", id.clone())
			.with("name", s(js_string(prop.get("id"))))
			.with("size", nums(&size.iter().map(|v| r2(*v)).collect::<Vec<_>>()))
			.with("base", nums(&[at[0], at[1] - size.get(1).copied().unwrap_or(f64::NAN) / 2.0, at.get(2).copied().unwrap_or(f64::NAN)].map(r2)))
			.with("turn", n(fin(prop.get("turn"), 0.0)))
			.with("sphere", b(sphere));
		if truthy(prop.get("moves")) {
			bx.set("moves", b(true));
		}
		if met.iter().any(|(x, _)| *x == k) {
			bx.set("contacts", b(true));
		}
		match next.iter_mut().find(|(x, _)| *x == k) {
			Some(e) => e.1 = bx.done(),
			None => next.push((k, bx.done())),
		}
	}
	BOXES.with(|m| m.borrow_mut().insert(key.to_string(), next));
	FLOORS.with(|m| m.borrow_mut().insert(key.to_string(), floor));
	TOUCHES.with(|m| m.borrow_mut().insert(key.to_string(), Touches { list: met, sizes: None }));
}
/// `rememberBoxes(key, scene, placed = {}, floor = [], motion = null)`.
pub fn remember_boxes(key: &JsVal, scene: &JsVal, placed: &JsVal, floor: &JsVal, motion: &JsVal) -> Res<JsVal> {
	let fl_ = arr(floor).iter().map(|p| { let x = fl(p); [x[0], x[1]] }).collect();
	remember_boxes_v(&js_string(key), scene, if matches!(placed, JsVal::Undef) { &NULL } else { placed }, fl_, if truthy(motion) { Some((motion.get("clip"), motion.get("spec"))) } else { None });
	Ok(JsVal::Fn("undo".into(), None))
}
/// contactLines(key).
pub fn contact_lines_v(key: &str) -> Vec<String> {
	TOUCHES.with(|m| m.borrow().get(key).map(|t| t.list.iter().map(|(id, t)| contact_line_of(&format!("{} ({id})", t.name), &t.rows)).collect()).unwrap_or_default())
}
pub fn contact_lines(key: &JsVal) -> Res<JsVal> {
	Ok(strs(&contact_lines_v(&js_string(key))))
}
/// sideLines(key).
pub fn side_lines_v(key: &str) -> Vec<String> {
	TOUCHES.with(|m| m.borrow().get(key).map(|t| t.list.iter().filter(|(_, t)| !t.sides.is_empty()).map(|(id, t)| side_line_of(&format!("{} ({id})", t.name), &t.sides)).collect()).unwrap_or_default())
}
pub fn side_lines(key: &JsVal) -> Res<JsVal> {
	Ok(strs(&side_lines_v(&js_string(key))))
}
fn turn_of(row: &JsVal) -> [f64; 4] {
	let h = [fin(row.get("rotX"), 0.0), fin(row.get("rot"), 0.0), fin(row.get("rotZ"), 0.0)].map(|v| (v * RAD) / 2.0);
	let (cx, cy, cz) = (cos(h[0]), cos(h[1]), cos(h[2]));
	let (sx, sy, sz) = (sin(h[0]), sin(h[1]), sin(h[2]));
	[sx * cy * cz + cx * sy * sz, cx * sy * cz - sx * cy * sz, cx * cy * sz + sx * sy * cz, cx * cy * cz - sx * sy * sz]
}
fn spin(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
	let t = [2.0 * (q[1] * v[2] - q[2] * v[1]), 2.0 * (q[2] * v[0] - q[0] * v[2]), 2.0 * (q[0] * v[1] - q[1] * v[0])];
	[v[0] + q[3] * t[0] + (q[1] * t[2] - q[2] * t[1]), v[1] + q[3] * t[1] + (q[2] * t[0] - q[0] * t[2]), v[2] + q[3] * t[2] + (q[0] * t[1] - q[1] * t[0])]
}
fn own_of(row: &JsVal, p: [f64; 3]) -> [f64; 3] {
	let q = turn_of(row);
	spin([-q[0], -q[1], -q[2], q[3]], [p[0] - fin(row.get("x"), 0.0), p[1] - fin(row.get("y"), 0.0), p[2] - fin(row.get("z"), 0.0)])
}
fn from_own(row: &JsVal, p: [f64; 3]) -> [f64; 3] {
	let w = spin(turn_of(row), p);
	[w[0] + fin(row.get("x"), 0.0), w[1] + fin(row.get("y"), 0.0), w[2] + fin(row.get("z"), 0.0)]
}
/// gapLines(key, ids, rows, command): Map(id -> line | null).
fn gap_lines(key: &str, ids: &[String], rows: &dyn Fn(&str) -> Option<JsVal>, hub: &mut dyn Hub, drawn: bool) -> Result<Vec<(String, Option<String>)>, JsErr> {
	let touched = TOUCHES.with(|m| m.borrow().get(key).cloned()).unwrap_or_default();
	let list: Vec<&(String, Touch)> = ids.iter().filter_map(|id| touched.list.iter().find(|(k, _)| k == id)).collect();
	if list.is_empty() {
		return Ok(vec![]);
	}
	struct Framed {
		id: String,
		t: Touch,
		off: bool,
		probes: Probes,
		points: Vec<Vec<[f64; 3]>>,
		solids: Vec<JsVal>,
	}
	let framed: Vec<Framed> = list
		.iter()
		.map(|(id, t)| {
			let row = rows(id);
			let attach = row.as_ref().map(|r| r.get("attach").clone()).unwrap_or(U);
			let still = t.still && row.is_some() && !truthy(&attach);
			let on = if truthy(&attach) && same_key(t.bone.get("bone"), or(attach.get("bone"), &s("root"))) { Some(t.bone.get("local").clone()) } else { None };
			let own = |w: [f64; 3], l: [f64; 3]| if still { own_of(row.as_ref().unwrap(), w) } else if let Some(o_) = &on { own_of(row.as_ref().unwrap(), from_own(o_, l)) } else { l };
			let mut probes = t.probes.clone();
			for sp in probes.seats.iter_mut() {
				sp.2 = own(sp.3, sp.2);
			}
			let points: Vec<Vec<[f64; 3]>> = t.probes.parts.iter().map(|p| p.3.iter().enumerate().map(|(i, w)| own(*w, p.2[i])).collect()).chain(t.probes.inside.iter().map(|p| p.4.iter().enumerate().map(|(i, w)| own(*w, p.3[i])).collect())).collect();
			let solids: Vec<JsVal> = t.probes.solids.iter().map(|sd| a(sd.4.iter().enumerate().map(|(i, pts)| o(vec![("v", a(pts.iter().enumerate().map(|(k, w)| nums(&own(*w, sd.3[i][k]))).collect())), ("t", sd.2.get(i).cloned().unwrap_or(U))])).collect())).collect();
			Framed { id: id.clone(), t: t.clone(), off: truthy(&attach) && on.is_none(), probes, points, solids }
		})
		.collect();
	let objects: Vec<JsVal> = framed
		.iter()
		.filter(|f| !f.off)
		.map(|f| {
			let mut ob = Ob::new().with("id", s(f.id.clone())).with("points", a(f.points.iter().map(|l| a(l.iter().map(|p| nums(p)).collect())).collect())).with("columns", a(f.probes.seats.iter().map(|sp| nums(&[sp.2[0], sp.2[2], sp.2[1]])).collect()));
			if !f.solids.is_empty() {
				ob.set("solids", a(f.solids.clone()));
			}
			ob.done()
		})
		.collect();
	let mut args = Ob::new().with("objects", a(objects));
	if drawn {
		args.set("drawn", b(true));
	}
	let answer = hub.contact_gaps(&args.done())?;
	let mut out = Vec::new();
	for f in framed {
		let got = arr(answer.get("objects")).iter().rev().find(|e| e.get("id").str() == Some(f.id.as_str())).cloned().unwrap_or(U);
		let label = format!("{} ({})", f.t.name, f.id);
		let nparts = f.probes.parts.len();
		let line = if f.off {
			Some(format!("{label}: not on the bone the motion carries it on, so not measured"))
		} else if truthy(got.get("drawn")) {
			let pts = arr(got.get("points"));
			let measured = measured_of(&o(vec![("parts", a(pts.iter().take(nparts).cloned().collect())), ("inside", a(pts.iter().skip(nparts).cloned().collect())), ("seats", got.get("columns").clone()), ("solids", got.get("solids").clone())]));
			let (gaps, within, free) = gaps_of_rows(&f.t.rows, &f.probes, &measured);
			gap_line_of(&label, &gaps, within, &free)
		} else {
			Some(format!("{label}: not drawn now, so not measured"))
		};
		match out.iter_mut().find(|(k, _): &&mut (String, Option<String>)| *k == f.id) {
			Some(e) => e.1 = line,
			None => out.push((f.id.clone(), line)),
		}
	}
	Ok(out)
}
/// installFit(key, hub): { contacts, sides?, gaps } or {} when no body meets an object.
pub fn install_fit_v(key: &str, hub: &mut dyn Hub) -> JsVal {
	let contacts = contact_lines_v(key);
	let sides = side_lines_v(key);
	if contacts.is_empty() {
		return o(vec![]);
	}
	let mut ob = Ob::new().with("contacts", strs(&contacts));
	if !sides.is_empty() {
		ob.set("sides", strs(&sides));
	}
	let run = (|| -> Result<JsVal, JsErr> {
		let read = hub.describe(&o(vec![]))?;
		let rows: Vec<JsVal> = arr(read.get("objects")).to_vec();
		let ids: Vec<String> = TOUCHES.with(|m| m.borrow().get(key).map(|t| t.list.iter().map(|(k, _)| k.clone()).collect()).unwrap_or_default());
		let lines = gap_lines(key, &ids, &|id| rows.iter().rev().find(|r| r.get("id").str() == Some(id)).cloned(), hub, true)?;
		Ok(a(lines.into_iter().filter_map(|(_, l)| l.filter(|x| !x.is_empty()).map(s)).collect()))
	})();
	match run {
		Ok(g) => ob.set("gaps", g),
		Err(e) => ob.set("gaps", o(vec![("status", s("unavailable")), ("reason", s(e.message))])),
	};
	ob.done()
}
/// `installFit(key, hub)` (async in the JS; hub: the Studio's commands: install_fit_v).
pub fn install_fit(key: &JsVal, hub: &JsVal) -> Res<JsVal> {
	Err(thrown("installFit reads the Studio through a Hub: call install_fit_v"))
}
/// rememberBodies(key, list).
pub fn remember_bodies_v(key: &str, list: &[JsVal]) {
	BODIES.with(|m| m.borrow_mut().insert(key.to_string(), list.iter().map(|x| (js_string(x.get("id")), x.clone())).collect()));
	TOUCHES.with(|m| {
		if let Some(t) = m.borrow_mut().get_mut(key) {
			t.sizes = Some(list.iter().map(|x| (js_string(x.get("id")), to_number(x.get("scale")))).collect());
		}
	});
}
pub fn remember_bodies(key: &JsVal, list: &JsVal) -> Res<JsVal> {
	remember_bodies_v(&js_string(key), arr(list));
	Ok(U)
}
/// bodyFitOf(body, row).
pub fn body_fit_of(body: &JsVal, row: &JsVal) -> Res<JsVal> {
	let sc = fin(row.get("scale"), 1.0);
	let bs = to_number(body.get("scale"));
	Ok(if truthy(row) && (sc - bs).abs() > 1e-6 { strs(&[format!("scale {}, the motion's {}: the take plays {} times as large about the character's place", ns(r2(sc)), ns(r2(bs)), ns(r2(sc / bs)))]) } else { a(vec![]) })
}
fn inside_rect(p: [f64; 2], c: [f64; 2], deg: f64, half: [f64; 2]) -> bool {
	let an = deg * RAD;
	let (dx, dz) = (p[0] - c[0], p[1] - c[1]);
	let u = dx * cos(an) - dz * sin(an);
	let v = dx * sin(an) + dz * cos(an);
	u.abs() <= half[0] && v.abs() <= half[1]
}
fn overlap(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
	max2(0.0, min2(a1, b1) - max2(a0, b0))
}
/// fitOf(box, row, floor).
pub fn fit_of_v(bx: &JsVal, row: &JsVal, floor: &[[f64; 2]]) -> Vec<String> {
	if !truthy(row) {
		return vec!["removed: the motion uses it".into()];
	}
	if truthy(row.get("hidden")) {
		return vec!["hidden: the motion uses it".into()];
	}
	let mut out = Vec::new();
	let base = [fin(row.get("x"), 0.0), fin(row.get("y"), 0.0), fin(row.get("z"), 0.0)];
	let bb = fl(bx.get("base"));
	let bs = fl(bx.get("size"));
	let d: Vec<f64> = (0..3).map(|k| base[k] - bb[k]).collect();
	let size = [fin(row.get("footprint").get("width"), 1.0) * fin(row.get("scaleX"), 1.0), fin(row.get("height"), 1.0) * fin(row.get("scaleY"), 1.0), fin(row.get("footprint").get("depth"), 1.0) * fin(row.get("scaleZ"), 1.0)];
	if truthy(bx.get("moves")) {
		let contacts = truthy(bx.get("contacts"));
		for (k, label) in ["width (x)", "height", "depth (z)"].iter().enumerate() {
			if (size[k] - bs[k]).abs() > SIZE {
				let over = if contacts { format!("{} m {} ", ns(r2((size[k] - bs[k]).abs())), if size[k] > bs[k] { "over" } else { "under" }) } else { String::new() };
				out.push(format!("{label} {} m, {over}the box's {} m", ns(r2(size[k])), ns(bs[k])));
			}
		}
		return out;
	}
	let list = |v: &[f64]| v.iter().map(|x| ns(*x)).collect::<Vec<_>>().join(", ");
	if hypot(&d) > PLACE {
		out.push(format!("base at [{}], the box's at [{}]", list(&base.map(r2)), list(&bb)));
	}
	let turn = to_number(bx.get("turn"));
	let sphere = truthy(bx.get("sphere"));
	if !sphere && angle(fin(row.get("rot"), 0.0), turn) > TURN {
		out.push(format!("turn {}°, the box's {}°", ns(r2(fin(row.get("rot"), 0.0))), ns(r2(turn))));
	}
	let tops = if is_arr(row.get("tops")) { arr(row.get("tops")).to_vec() } else { vec![] };
	let (w, h, dd) = (bs[0], bs[1], bs[2]);
	if !sphere && !tops.is_empty() {
		let covers = |t: &JsVal| (to_number(t.get("y")) - h).abs() <= TOP && overlap(to_number(t.get("x0")), to_number(t.get("x1")), -w / 2.0, w / 2.0) * overlap(to_number(t.get("z0")), to_number(t.get("z1")), -dd / 2.0, dd / 2.0) >= COVER * w * dd;
		if !tops.iter().any(covers) {
			out.push(format!("no flat top at the box's top ({} m over its base, within {} m) over half its footprint; its flat tops (height over its base: width x depth m): {}", ns(h), ns(TOP), tops.iter().map(|t| format!("{}: {} x {}", ns(r2(to_number(t.get("y")))), ns(r2(to_number(t.get("x1")) - to_number(t.get("x0")))), ns(r2(to_number(t.get("z1")) - to_number(t.get("z0")))))).collect::<Vec<_>>().join(", ")));
		}
	}
	let on_feet = floor.iter().filter(|p| inside_rect(**p, [base[0], base[2]], fin(row.get("rot"), 0.0), [size[0] / 2.0, size[2] / 2.0]) && !inside_rect(**p, [bb[0], bb[2]], turn, [w / 2.0, dd / 2.0])).count();
	if on_feet > 0 {
		out.push(format!("footprint {} x {} m reaches past the box ({} x {} m) onto floor the feet use ({on_feet} cell{} of {} m)", ns(r2(size[0])), ns(r2(size[2])), ns(w), ns(dd), if on_feet == 1 { "" } else { "s" }, ns(FLOOR_CELL)));
	}
	out
}
pub fn fit_of(box_: &JsVal, row: &JsVal, floor: &JsVal) -> Res<JsVal> {
	let fl_: Vec<[f64; 2]> = arr(floor).iter().map(|p| { let x = fl(p); [x[0], x[1]] }).collect();
	Ok(strs(&fit_of_v(box_, row, &fl_)))
}
/// floorCells(clip).
pub fn floor_cells_v(clip: &JsVal) -> Vec<[f64; 2]> {
	let mut cells: Vec<(String, [f64; 2])> = Vec::new();
	for fig in arr(clip.get("characters")) {
		let pos = fl(fig.get("pos"));
		let mut k = 0;
		while k + 2 < pos.len() {
			if !(pos[k + 1] >= FOOT) {
				let i = (pos[k] / FLOOR_CELL).floor();
				let j = (pos[k + 2] / FLOOR_CELL).floor();
				let key = format!("{},{}", ns(i), ns(j));
				let v = [r2((i + 0.5) * FLOOR_CELL), r2((j + 0.5) * FLOOR_CELL)];
				match cells.iter_mut().find(|(x, _)| *x == key) {
					Some(e) => e.1 = v,
					None => cells.push((key, v)),
				}
			}
			k += 3;
		}
	}
	cells.into_iter().map(|(_, v)| v).collect()
}
pub fn floor_cells(clip: &JsVal) -> Res<JsVal> {
	Ok(a(floor_cells_v(clip).iter().map(|p| nums(p)).collect()))
}
/// usedText(boxes, travel).
pub fn used_text_v(used: &[(String, JsVal)], travel: &[JsVal]) -> Option<String> {
	let mut parts = Vec::new();
	if !used.is_empty() {
		parts.push(format!(
			"The motion uses these objects as boxes (id: width x height x depth m, base [x, y, z], turn): {}.",
			used.iter().map(|(_, bx)| format!("{} ({}): {}, [{}]{}", js_string(bx.get("id")), js_string(bx.get("name")), fl(bx.get("size")).iter().map(|x| ns(*x)).collect::<Vec<_>>().join(" x "), fl(bx.get("base")).iter().map(|x| ns(*x)).collect::<Vec<_>>().join(", "), if truthy(bx.get("turn")) { format!(", {}°", ns(r2(to_number(bx.get("turn"))))) } else { String::new() })).collect::<Vec<_>>().join("; ")
		));
	}
	if !travel.is_empty() {
		parts.push(format!("The bodies cross the floor: {}.", travel.iter().map(|t| format!("{} within x {}, z {}", js_string(t.get("id")), fl(t.get("x")).iter().map(|x| ns(*x)).collect::<Vec<_>>().join(" to "), fl(t.get("z")).iter().map(|x| ns(*x)).collect::<Vec<_>>().join(" to "))).collect::<Vec<_>>().join("; ")));
	}
	if parts.is_empty() { None } else { Some(parts.join(" ")) }
}
pub fn used_text(used: &JsVal, travel: &JsVal) -> Res<JsVal> {
	let list: Vec<(String, JsVal)> = match used { JsVal::Map(m) => m.iter().map(|(k, v)| (js_string(k), v.clone())).collect(), _ => vec![] };
	Ok(used_text_v(&list, arr(travel)).map(s).unwrap_or(NULL))
}
/// boxesOf(key), floorOf(key), bodiesOf(key).
pub fn boxes_of_v(key: &str) -> Vec<(String, JsVal)> {
	BOXES.with(|m| m.borrow().get(key).cloned().unwrap_or_default())
}
pub fn floor_of_v(key: &str) -> Vec<[f64; 2]> {
	FLOORS.with(|m| m.borrow().get(key).cloned().unwrap_or_default())
}
pub fn boxes_of(key: &JsVal) -> Res<JsVal> {
	Ok(JsVal::map(boxes_of_v(&js_string(key)).into_iter().map(|(k, v)| (s(k), v)).collect()))
}
pub fn floor_of(key: &JsVal) -> Res<JsVal> {
	Ok(a(floor_of_v(&js_string(key)).iter().map(|p| nums(p)).collect()))
}
pub fn bodies_of(key: &JsVal) -> Res<JsVal> {
	Ok(JsVal::map(BODIES.with(|m| m.borrow().get(&js_string(key)).cloned().unwrap_or_default()).into_iter().map(|(k, v)| (s(k), v)).collect()))
}
/// changedFit(ids, rows, used, floor).
pub fn changed_fit_v(ids: &[JsVal], rows: &[JsVal], used: &[(String, JsVal)], floor: &[[f64; 2]]) -> JsVal {
	let mut objects = Vec::new();
	for id in ids {
		let k = js_string(id);
		let row = rows.iter().rev().find(|r| same_key(r.get("id"), id)).cloned();
		let bx = used.iter().find(|(x, _)| *x == k).map(|(_, v)| v.clone());
		let differs = match (&bx, &row) {
			(Some(bx), _) => fit_of_v(bx, row.as_ref().unwrap_or(&U), floor),
			(None, Some(r)) => on_feet_of(r, floor),
			_ => vec![],
		};
		if !differs.is_empty() {
			let name = bx.as_ref().map(|x| x.get("name").clone()).unwrap_or_else(|| s(row.as_ref().map(|r| if r.get("name").is_nullish() { k.clone() } else { js_string(r.get("name")) }).unwrap_or(k.clone())));
			objects.push(o(vec![("id", id.clone()), ("name", name), ("differs", strs(&differs))]));
		}
	}
	if objects.is_empty() {
		return NULL;
	}
	let contact = objects.iter().any(|e| used.iter().find(|(x, _)| *x == js_string(e.get("id"))).is_some_and(|(_, v)| truthy(v.get("contacts"))));
	o(vec![("fits", b(false)), ("objects", a(objects)), ("note", s(if contact { "The motion was written against these boxes and meets them at its contacts. Fit the look so a drawn part is at each contact (gaps: how far each is off), or call motion again: it is written for the objects as they then are." } else { "The motion was written against these boxes. Where the body meets an object (its top, the floor around it, a prop the hands hold), its look should match its box: fit the look to the box there." }))])
}
fn on_feet_of(row: &JsVal, floor: &[[f64; 2]]) -> Vec<String> {
	let size = [fin(row.get("footprint").get("width"), 1.0) * fin(row.get("scaleX"), 1.0), fin(row.get("height"), 1.0) * fin(row.get("scaleY"), 1.0), fin(row.get("footprint").get("depth"), 1.0) * fin(row.get("scaleZ"), 1.0)];
	if truthy(row.get("hidden")) || truthy(row.get("attach")) || size[1] < 0.03 {
		return vec![];
	}
	let cells = floor.iter().filter(|p| inside_rect(**p, [fin(row.get("x"), 0.0), fin(row.get("z"), 0.0)], fin(row.get("rot"), 0.0), [size[0] / 2.0, size[2] / 2.0])).count();
	if cells > 0 {
		vec![format!("footprint {} x {} m, {} m tall, at [{}, {}] stands on floor the feet use ({cells} cell{} of {} m); the motion was written without it", ns(r2(size[0])), ns(r2(size[2])), ns(r2(size[1])), ns(r2(fin(row.get("x"), 0.0))), ns(r2(fin(row.get("z"), 0.0))), if cells == 1 { "" } else { "s" }, ns(FLOOR_CELL))]
	} else {
		vec![]
	}
}
pub fn changed_fit(ids: &JsVal, rows: &JsVal, used: &JsVal, floor: &JsVal) -> Res<JsVal> {
	let list: Vec<(String, JsVal)> = match used { JsVal::Map(m) => m.iter().map(|(k, v)| (js_string(k), v.clone())).collect(), _ => vec![] };
	let fl_: Vec<[f64; 2]> = arr(floor).iter().map(|p| { let x = fl(p); [x[0], x[1]] }).collect();
	Ok(changed_fit_v(arr(ids), arr(rows), &list, &fl_))
}
/// `turnFitView({ value, env, hub })`: the page's tool wrapper (not ported: the kernel arm has no page tools).
pub fn turn_fit_view(arg0: &JsVal) -> Res<JsVal> {
	Err(thrown("turnFitView wraps the page's tools: not ported (PORT-told.md)"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![]
}
