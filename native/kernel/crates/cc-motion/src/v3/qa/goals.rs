//! qa/goals.js: goals (C8): what the motion must achieve, measured on the compiled frames. A goal names one predicate
//! and the frames it must hold on (at: an absolute frame or [f0, f1]):
//!   near:  [a, b]  refDistance(a, b) <= tol (default 0.05 m); a round body's .top and the mouth measure its rim
//!   above: [a, b]  a.y - b.y >= by (default 0 m)
//!   moved: ref     an object's point (default its base) is at least by (default 0.05 m) from where the scene put it;
//!                  any other point ref gets at least by from where it was at at[0]: one value, its farthest frame
//!   still: ref     the point stays within tol (default 0.01 m) of the same home moved measures from
//!   speed: ref     the point's speed (central difference, m/s) is at least by (no default)
//! mode "all" (every frame of at; the default, except speed) or "any" (one frame; speed's default). after / before:
//! "<goal name>" cut at to the frames after (before) the first frame the named goal holds. A named goal that never
//! holds, or holds too late, leaves no frames: the goal fails with value and at null and one GOAL issue (value 0.01) at
//! at[0]. Each goal answers one result { name, kind, ok, value, at, need }. A failed goal adds GOAL issues (value =
//! the shortfall, limit 0): "all" one per failing frame, "any" one, at the best frame. Issue frames index out.frames
//! (out.f0 + i); goals[].at and every frame in a message are absolute.
use super::fmt::m3;
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

/// The goal predicates, one per goal.
pub const GOAL_KINDS: [&str; 5] = ["near", "above", "moved", "still", "speed"];
fn default_need(kind: &str) -> Option<f64> {
	match kind {
		"near" => Some(0.05),
		"above" => Some(0.0),
		"moved" => Some(0.05),
		"still" => Some(0.01),
		_ => None,
	}
}
/// Predicates met at value <= need (tol); the others are met at value >= need (by).
fn at_most(kind: &str) -> bool {
	kind == "near" || kind == "still"
}
/// Predicates on one point ref (the others take [ref, ref]).
pub const ONE_REF: [&str; 3] = ["moved", "still", "speed"];

/// `${v}` of a value as a template literal writes it.
pub fn vstr(v: &Value) -> String {
	match v {
		Value::Str(t) => t.clone(),
		Value::Num(n) => ns(*n),
		Value::Bool(b) => b.to_string(),
		Value::Null => "null".into(),
		Value::Arr(a) => a.iter().map(|x| if x.is_null() { String::new() } else { vstr(x) }).collect::<Vec<_>>().join(","),
		Value::Obj(_) => "[object Object]".into(),
	}
}

/// The predicates goal g names (validation wants exactly one).
pub fn goal_kinds(g: &Value) -> Vec<&'static str> {
	GOAL_KINDS.iter().copied().filter(|k| g.get(k).is_some()).collect()
}
/// A goal's name: its own, else its place in spec.goals ("goals[1]").
pub fn goal_name(g: &Value, i: usize) -> String {
	match g.get("name") {
		Some(n) if !n.is_null() => vstr(n),
		_ => format!("goals[{i}]"),
	}
}
/// The bound: tol for near and still, by for above, moved and speed.
pub fn goal_need(g: &Value, kind: &str) -> Option<f64> {
	let own = get(g, if at_most(kind) { "tol" } else { "by" });
	if own.is_null() {
		default_need(kind)
	} else {
		Some(num(own).unwrap_or(f64::NAN))
	}
}
/// "all" or "any": the goal's own, else any for speed and all for the rest.
fn goal_mode(g: &Value, kind: &str) -> String {
	match s(get(g, "mode")) {
		Some(m) => m.into(),
		None => (if kind == "speed" { "any" } else { "all" }).into(),
	}
}

fn named_point(r: &str) -> Option<(&str, &str)> {
	let body = r.strip_prefix("object:")?;
	let dot = body.rfind('.')?;
	let (id, which) = (&body[..dot], &body[dot + 1..]);
	(!id.is_empty() && matches!(which, "center" | "top" | "base" | "rim")).then_some((id, which))
}

/// moved and still measure the named point of an object ref (its base when none is named), any other ref as it is.
pub fn moved_ref(r: &str) -> String {
	if !r.starts_with("object:") || named_point(r).is_some() {
		r.to_string()
	} else {
		format!("{r}.base")
	}
}

/// Where the scene put the point of a moved object ref: the same AABB point refs.js answers, from the scene boxes.
fn scene_point(out: &dyn Out, scene: &Value, r: &str) -> Option<V3> {
	let m = moved_ref(r);
	let (id, which) = named_point(&m)?;
	let boxes: Vec<Value> = out.parts_of(scene, id).iter().map(|p| get(get(scene, "objects"), p).clone()).collect();
	if boxes.is_empty() {
		return None;
	}
	if which == "rim" {
		return Some(out.opening_of(&boxes));
	}
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for bv in &boxes {
		let b = ObjBox::of(bv);
		let h = b.h();
		for x in [-1.0, 1.0] {
			for y in [0.0, 2.0] {
				for z in [-1.0, 1.0] {
					let p = add(b.pos, apply(&b.r, [x * h[0], y * h[1], z * h[2]]));
					for i in 0..3 {
						lo[i] = jm::min(lo[i], p[i]);
						hi[i] = jm::max(hi[i], p[i]);
					}
				}
			}
		}
	}
	let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
	Some(match which {
		"top" => [c[0], hi[1], c[2]],
		"base" => [c[0], lo[1], c[2]],
		_ => c,
	})
}

/// The point ref of a moved or still goal.
fn home_ref(g: &Value) -> String {
	let m = get(g, "moved");
	vstr(if m.is_null() { get(g, "still") } else { m })
}

/// at as [a, b].
fn at_span(g: &Value) -> (i64, i64) {
	let at = get(g, "at");
	match at.as_arr() {
		Some(a) => (num(at_i(a, 0)).unwrap_or(f64::NAN) as i64, num(at_i(a, 1)).unwrap_or(f64::NAN) as i64),
		None => {
			let f = num(at).unwrap_or(f64::NAN) as i64;
			(f, f)
		}
	}
}
fn at_i(a: &[Value], i: usize) -> &Value {
	a.get(i).unwrap_or(&NULL)
}

/// Where a moved or still goal measures from: an object's point where the scene put it, any other point where it is at
/// `from` (default at[0]).
pub fn moved_home(out: &dyn Out, g: &Value, from: Option<i64>) -> Option<V3> {
	let r = home_ref(g);
	if r.starts_with("object:") {
		scene_point(out, out.scene(), &r)
	} else {
		out.ref_point(from.unwrap_or(at_span(g).0), &r)
	}
}

/// The speed of point ref at absolute frame f (m/s): central difference, one-sided at the window's edges.
fn speed_at(out: &dyn Out, r: &str, f: i64) -> Option<f64> {
	let p = out.ref_point(f, r)?;
	let fps = out.fps().unwrap_or(24.0);
	let (a, b) = (out.ref_point(f - 1, r), out.ref_point(f + 1, r));
	if let (Some(a), Some(b)) = (a, b) {
		return Some((len(sub(b, a)) * fps) / 2.0);
	}
	a.or(b).map(|q| len(sub(p, q)) * fps)
}

const MOUTH: &str = "landmark:mouth";
fn top_id(r: &str) -> Option<&str> {
	r.strip_prefix("object:")?.strip_suffix(".top").filter(|id| !id.is_empty())
}

fn near_pair(g: &Value) -> (String, String) {
	let n = get(g, "near");
	(vstr(at(n, 0)), vstr(at(n, 1)))
}

/// A near goal of an object's .top and the mouth, on a body whose highest part is round (a cylinder), measures its
/// opening's rim nearest the mouth (refs.js .rim). -> the refs measured, and whether they differ from g.near.
pub fn near_refs(out: &dyn Out, scene: &Value, g: &Value) -> ((String, String), bool) {
	let (a, b) = near_pair(g);
	let top = [top_id(&a), top_id(&b)];
	let i = if top[0].is_some() && b == MOUTH {
		0
	} else if top[1].is_some() && a == MOUTH {
		1
	} else {
		return ((a, b), false);
	};
	let id = top[i].unwrap_or("").to_string();
	let parts: Vec<Value> = out
		.parts_of(scene, &id)
		.iter()
		.map(|p| get(get(scene, "objects"), p).clone())
		.filter(|p| truthy(get(p, "half")) && truthy(get(p, "pos")) && truthy(get(p, "R")))
		.collect();
	let top_y = |p: &Value| num(at(get(p, "pos"), 1)).unwrap_or(f64::NAN) + 2.0 * num(at(get(p, "half"), 1)).unwrap_or(f64::NAN);
	let high = parts.iter().skip(1).fold(parts.first(), |p, q| match p {
		Some(p) if !(top_y(q) > top_y(p)) => Some(p),
		_ => Some(q),
	});
	if high.and_then(|h| s(get(h, "renderer"))) != Some("cylinder") {
		return ((a, b), false);
	}
	let rim = format!("object:{id}.rim");
	(if i == 0 { (rim, b) } else { (a, rim) }, true)
}

/// What a near goal's .top measured, said in its message (refs.js).
fn top_note(out: &dyn Out, scene: &Value, g: &Value) -> String {
	let (a, b) = near_pair(g);
	let Some(r) = [a, b].into_iter().find(|r| top_id(r).is_some()) else { return String::new() };
	let id = top_id(&r).unwrap_or("");
	if near_refs(out, scene, g).1 {
		format!(" (measured at {id}'s rim nearest the mouth, object:{id}.rim; its .top is its bounding box's top)")
	} else {
		format!(" ({r} is the top-face centre of its world bounding box; object:{id}.rim is its opening, which tilts with it)")
	}
}

/// The measured value of goal g at absolute frame f (metres, m/s for speed), or None when a ref is unknown there.
fn measure(out: &dyn Out, g: &Value, kind: &str, f: i64, home: Option<V3>) -> Option<f64> {
	match kind {
		"near" => {
			let ((a, b), _) = near_refs(out, out.scene(), g);
			out.ref_distance(f, &a, &b)
		}
		"above" => {
			let ab = get(g, "above");
			let a = out.ref_point(f, &vstr(at(ab, 0)))?;
			let b = out.ref_point(f, &vstr(at(ab, 1)))?;
			Some(a[1] - b[1])
		}
		"speed" => speed_at(out, &vstr(get(g, "speed")), f),
		_ => {
			let home = home?;
			let p = out.ref_point(f, &moved_ref(&home_ref(g)))?;
			Some(len(sub(p, home)))
		}
	}
}

/// How far value v is from meeting the bound (> 0 fails).
fn short_of(kind: &str, v: f64, need: Option<f64>) -> f64 {
	let need = need.unwrap_or(f64::NAN);
	if at_most(kind) {
		v - need
	} else {
		need - v
	}
}
fn round4(x: f64) -> f64 {
	jm::max(1e-4, jm::round(x * 1e4) / 1e4)
}

#[derive(Clone, Copy, Debug)]
struct Row {
	f: i64,
	v: f64,
	short: f64,
}

/// The goal state goalChecks and goalWindow share: { out, goals, names, f0, last, events, visiting }.
struct State<'a> {
	out: &'a dyn Out,
	goals: &'a [Value],
	names: Vec<(String, usize)>,
	f0: i64,
	last: i64,
	events: Vec<(usize, Option<Option<i64>>)>,
	visiting: Vec<usize>,
}

impl<'a> State<'a> {
	fn new(out: &'a dyn Out, goals: &'a [Value]) -> State<'a> {
		let f0 = out.f0();
		let mut names: Vec<(String, usize)> = Vec::new();
		for (j, g) in goals.iter().enumerate() {
			let n = goal_name(g, j);
			match names.iter_mut().find(|(k, _)| *k == n) {
				Some(e) => e.1 = j,
				None => names.push((n, j)),
			}
		}
		State { out, goals, names, f0, last: f0 + out.frames().len() as i64 - 1, events: Vec::new(), visiting: Vec::new() }
	}
	fn name(&self, n: &str) -> Option<usize> {
		self.names.iter().find(|(k, _)| k == n).map(|(_, j)| *j)
	}
}

/// The measured frames of goal g over [a, b], and the frame its point is measured from (a point's moved or still).
fn rows_of(x: &State, g: &Value, kind: &str, a: i64, b: i64) -> (Vec<Row>, Option<i64>) {
	let need = goal_need(g, kind);
	let mv = kind == "moved" || kind == "still";
	let point = mv && !home_ref(g).starts_with("object:");
	// a point is measured from where it is at the window's first frame
	let home = if mv { moved_home(x.out, g, Some(a)) } else { None };
	let mut rows = Vec::new();
	let mut f = a.max(x.f0);
	while f <= b.min(x.last) {
		if let Some(v) = measure(x.out, g, kind, f, home) {
			rows.push(Row { f, v, short: short_of(kind, v, need) });
		}
		f += 1;
	}
	(rows, if point { Some(a) } else { None })
}

/// The frames goal i measures: at cut by after and before, or Wait when that leaves none, or Skip when unknown here.
#[derive(Clone, Debug, PartialEq)]
pub enum Window {
	Span(i64, i64),
	Wait(String),
	Skip,
}

/// The first frame goal j holds: Some(Some(f)), Some(None) when it never holds there, None when no frame of it is
/// measured.
fn event_of(x: &mut State, j: usize) -> Option<Option<i64>> {
	if let Some((_, e)) = x.events.iter().find(|(k, _)| *k == j) {
		return *e;
	}
	if x.visiting.contains(&j) {
		return Some(None);
	}
	x.visiting.push(j);
	let goals = x.goals;
	let g = &goals[j];
	let kind = goal_kinds(g).first().copied();
	let e = match kind.map(|_| window_of(x, j)) {
		Some(Window::Span(a, b)) => {
			let (rows, _) = rows_of(x, g, kind.unwrap_or(""), a, b);
			if rows.is_empty() {
				None
			} else {
				Some(rows.iter().find(|r| r.short <= 0.0).map(|r| r.f))
			}
		}
		Some(Window::Wait(_)) => Some(None),
		_ => None,
	};
	x.visiting.retain(|k| *k != j);
	x.events.push((j, e));
	e
}

fn window_of(x: &mut State, i: usize) -> Window {
	let goals = x.goals;
	let g = &goals[i];
	let (mut a, mut b) = at_span(g);
	for side in ["after", "before"] {
		let Some(other) = g.get(side) else { continue };
		let other = vstr(other);
		let j = x.name(&other);
		let Some(j) = j.filter(|j| *j != i) else { return Window::Wait(format!("{side} \"{other}\" names no other goal")) };
		match event_of(x, j) {
			None => return Window::Skip,
			Some(None) => return Window::Wait(format!("waits for \"{other}\" ({side}), which never holds")),
			Some(Some(e)) => {
				if side == "after" {
					a = a.max(e + 1);
				} else {
					b = b.min(e - 1);
				}
				if a > b {
					let at = get(g, "at");
					let span = match at.as_arr() {
						Some(v) => format!("{}-f{}", vstr(at_i(v, 0)), vstr(at_i(v, 1))),
						None => vstr(at),
					};
					return Window::Wait(format!("no frames left {side} \"{other}\" (it holds first at f{e}; at is f{span})"));
				}
			}
		}
	}
	Window::Span(a, b)
}

fn message(name: &str, kind: &str, row: &Row, need: Option<f64>, any: Option<(i64, i64)>, from: Option<i64>, note: &str) -> String {
	let where_ = match any {
		Some((a, b)) => format!("f{}, the best of f{a}-f{b}", row.f),
		None => format!("f{}", row.f),
	};
	let need = need.map_or("undefined".to_string(), ns);
	let v = ns(m3(row.v));
	match kind {
		"near" => format!("{name}: {v} m at {where_} (needs <= {need}){note}"),
		"above" => format!("{name}: {v} m above at {where_} (needs >= {need})"),
		"speed" => format!("{name}: {v} m/s at {where_} (needs >= {need})"),
		"still" => format!("{name}: {v} m from {} at {where_} (needs <= {need})", from.map_or("its scene pose".to_string(), |f| format!("f{f}"))),
		_ => format!("{name}: moved {v} m{} at {where_} (needs >= {need})", from.map_or(String::new(), |f| format!(" from f{f}"))),
	}
}

/// The frames goal i measures in compile result out (after/before applied) (hints-goal.js).
pub fn goal_window(out: &dyn Out, goals: &[Value], i: usize) -> Window {
	window_of(&mut State::new(out, goals), i)
}

/// One goal's result: { name, kind, ok, value, at, need } (need left out where the goal has none).
#[derive(Clone, Debug, PartialEq)]
pub struct GoalResult {
	pub name: String,
	pub kind: String,
	pub ok: bool,
	pub value: Option<f64>,
	pub at: Option<i64>,
	pub need: Option<f64>,
}

impl GoalResult {
	pub fn to_value(&self) -> Value {
		let mut v = Value::obj(vec![
			("name", Value::str(&self.name)),
			("kind", Value::str(&self.kind)),
			("ok", Value::Bool(self.ok)),
			("value", self.value.map_or(Value::Null, Value::Num)),
			("at", self.at.map_or(Value::Null, |f| Value::Num(f as f64))),
		]);
		if let Some(n) = self.need {
			v.set("need", Value::Num(n));
		}
		v
	}
}

/// goalChecks(out, goals) -> { issues, results }.
pub fn goal_checks(out: &dyn Out, goals: &[Value]) -> (Vec<Issue>, Vec<GoalResult>) {
	let mut issues = Vec::new();
	let mut results = Vec::new();
	let mut x = State::new(out, goals);
	let f0 = x.f0;
	for (i, g) in goals.iter().enumerate() {
		let Some(kind) = goal_kinds(g).first().copied() else { continue };
		let name = goal_name(g, i);
		let need = goal_need(g, kind);
		let w = window_of(&mut x, i);
		let at0 = at_span(g).0;
		let (a, b) = match w {
			Window::Skip => continue,
			Window::Wait(why) => {
				results.push(GoalResult { name: name.clone(), kind: kind.into(), ok: false, value: None, at: None, need });
				if at0 >= f0 && at0 <= x.last {
					issues.push(Issue { kind: "GOAL".into(), msg: format!("{name}: {why}"), frame: at0 - f0, value: 0.01, limit: 0.0 });
				}
				continue;
			}
			Window::Span(a, b) => (a, b),
		};
		let (mut rows, from) = rows_of(&x, g, kind, a, b);
		// a windowed trial compile (search.js) may not reach at; those frames cannot change there
		if rows.is_empty() {
			continue;
		}
		// a point's moved is one value: the farthest it gets from where it was at at[0]
		if kind == "moved" && from.is_some() {
			let far = rows.iter().skip(1).fold(rows[0], |p, r| if r.v > p.v { *r } else { p });
			rows = vec![far];
		}
		let any = goal_mode(g, kind) == "any";
		let cut = is_arr(get(g, "at")) && a != b;
		let pick = rows.iter().skip(1).fold(rows[0], |p, r| {
			let better = if any { r.short < p.short } else { r.short > p.short };
			if better {
				*r
			} else {
				p
			}
		});
		let ok = pick.short <= 0.0;
		results.push(GoalResult { name: name.clone(), kind: kind.into(), ok, value: Some(m3(pick.v)), at: Some(pick.f), need });
		if ok {
			continue;
		}
		let note = if kind == "near" { top_note(out, out.scene(), g) } else { String::new() };
		let failing: Vec<Row> = if any { vec![pick] } else { rows.iter().copied().filter(|r| r.short > 0.0).collect() };
		for r in failing {
			let span = if any && cut { Some((a, b)) } else { None };
			issues.push(Issue { kind: "GOAL".into(), msg: message(&name, kind, &r, need, span, from, &note), frame: r.f - f0, value: round4(r.short), limit: 0.0 });
		}
	}
	(issues, results)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn names_and_refs() {
		let g = cc_doc::json::parse(r#"{"near":["a","b"],"tol":0.02}"#).unwrap();
		assert_eq!(goal_kinds(&g), vec!["near"]);
		assert_eq!(goal_name(&g, 3), "goals[3]");
		assert_eq!(goal_need(&g, "near"), Some(0.02));
		let sp = cc_doc::json::parse(r#"{"speed":"prop:ball.c","name":"fast"}"#).unwrap();
		assert_eq!(goal_need(&sp, "speed"), None);
		assert_eq!(goal_mode(&sp, "speed"), "any");
		assert_eq!(goal_name(&sp, 0), "fast");
		assert_eq!(moved_ref("object:cup"), "object:cup.base");
		assert_eq!(moved_ref("object:cup.top"), "object:cup.top");
		assert_eq!(moved_ref("object:my.cup"), "object:my.cup.base");
		assert_eq!(moved_ref("prop:x.tip"), "prop:x.tip");
		assert_eq!(top_id("object:cup.top"), Some("cup"));
		assert_eq!(round4(0.00001), 1e-4);
		assert_eq!(round4(0.12345), 0.1235);
	}
	#[test]
	fn messages() {
		let r = Row { f: 40, v: 0.12345, short: 0.07 };
		assert_eq!(message("sip", "near", &r, Some(0.05), None, None, ""), "sip: 0.123 m at f40 (needs <= 0.05)");
		assert_eq!(message("go", "moved", &r, Some(0.05), Some((10, 50)), Some(10), ""), "go: moved 0.123 m from f10 at f40, the best of f10-f50 (needs >= 0.05)");
		assert_eq!(message("st", "still", &r, Some(0.01), None, None, ""), "st: 0.123 m from its scene pose at f40 (needs <= 0.01)");
	}
}
