//! qa/patch.js. C6. Hint fixes -> JSON Patch (RFC 6902, json-patch.js) on the agent's own spec.
//!
//! A hint function may return fix (unseen on the group, never in the output):
//!   { channel: "hand_l", f: 106, delta: [dx, dy, dz] | n }   move a keyed channel by delta at f
//!   { channel: "elbow_r", f: 120, value: [x, y, z] | n }      set a channel at f
//!   { path: "/fix/retime", value: true }                      set a spec path
//!   { path: "/anchors/cupHandle/p", delta: [dx, dy, dz] }     move a spec value by delta
//!   { channel: "root", f, delta, hold: true }                  move the body that stands at f
//!   { ops: userSpec => [{ op, path, value }] }                 the operations for the agent's spec (a second hand: load.js)
//!     + candidates: [ops, ...]                                 other ways to the same end, which compile repair alone
//!                                                              can price: g.candidates (unseen, never in the output)
//! Each becomes g.patch = [{ op, path, value }] against opts.userSpec (the spec as the agent sent it, use[] not
//! expanded): a user key that sets the channel within f +-2 -> replace /keys/<i>/set/<ch> (a delta: with the agent's
//! keys next to it that hold the same value, so a held pose moves whole instead of sliding from one end to the other); a
//! standIdle stance moved sideways -> /use/<i>/args/at; otherwise add /keys/- with the frame's value moved. A path fix
//! replaces the value, or adds it when only the last step is missing (or the top-level /fix object). A hold fix moves
//! what placed the body at f by the delta's x and z: a standIdle args.at, a walkTo's length (firstStep with 2 steps,
//! else step; its to when steps follow from it), or the run of the agent's root keys around f.
//! g.patch is set only when the patch applies to userSpec and changes it.
use super::seam_b::{has_own, items, nn, num, obj, Explain, Fix, Group, JsVal, KeyRef, Out};
use crate::math as jm;
use cc_doc::json::Value;

const NEAR: f64 = 2.0;
fn round4(v: &JsVal) -> JsVal {
	match v {
		JsVal::Arr(a) => JsVal::array(a.iter().map(round4).collect()),
		JsVal::Num(x) => JsVal::Num(jm::round(x * 1e4) / 1e4),
		_ => v.clone(),
	}
}
fn tokens(path: &str) -> Vec<String> {
	path.split('/').skip(1).map(|t| t.replace("~1", "/").replace("~0", "~")).collect()
}
fn pointer(parts: &[String]) -> String {
	parts.iter().map(|t| format!("/{}", t.replace('~', "~0").replace('/', "~1"))).collect()
}
fn is_num(x: &JsVal) -> bool {
	x.num().is_some_and(|n| n.is_finite())
}
fn op(o: &str, path: String, value: JsVal) -> JsVal {
	obj(vec![("op", JsVal::Str(o.into())), ("path", JsVal::Str(path)), ("value", value)])
}

/// The value at a JSON pointer, or None.
fn value_at(doc: &JsVal, parts: &[String]) -> Option<JsVal> {
	let mut node = doc;
	for t in parts {
		if !matches!(node, JsVal::Obj(_) | JsVal::Arr(_)) || !has_own(node, t) {
			return None;
		}
		node = node.get(t);
	}
	Some(node.clone())
}

/// v moved by d (same shape: a number, or a vector of numbers), else None.
fn moved(v: &JsVal, d: Option<&JsVal>) -> Option<JsVal> {
	let d = d?;
	if is_num(v) && is_num(d) {
		return Some(num(v.num()? + d.num()?));
	}
	let (a, b) = (v.arr()?, d.arr()?);
	if a.len() == b.len() && a.iter().all(is_num) && b.iter().all(is_num) {
		return Some(JsVal::array(a.iter().zip(b).map(|(x, y)| num(x.num().unwrap() + y.num().unwrap())).collect()));
	}
	None
}

fn keys(user: &JsVal) -> &[JsVal] {
	items(user.get("keys"))
}
fn key_f(k: &JsVal) -> f64 {
	nn(k.get("f"), f64::NAN)
}

/// The user key nearest f (within NEAR frames) that sets channel ch, as its index.
fn user_key(user: &JsVal, ch: &str, f: f64) -> Option<usize> {
	let ks = keys(user);
	let mut best: Option<usize> = None;
	for (i, k) in ks.iter().enumerate() {
		if !super::seam_b::truthy(k.get("set")) || !has_own(k.get("set"), ch) || !is_num(k.get("f")) || (key_f(k) - f).abs() > NEAR {
			continue;
		}
		if best.is_none_or(|b| (key_f(k) - f).abs() < (key_f(&ks[b]) - f).abs()) {
			best = Some(i);
		}
	}
	best
}

/// a and b the same channel value (a number or a vector) within 1e-6.
fn same(a: &JsVal, b: &JsVal) -> bool {
	if is_num(a) && is_num(b) {
		return (a.num().unwrap() - b.num().unwrap()).abs() <= 1e-6;
	}
	match (a.arr(), b.arr()) {
		(Some(x), Some(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| is_num(p) && is_num(q) && (p.num().unwrap() - q.num().unwrap()).abs() <= 1e-6),
		_ => false,
	}
}

/// /^keys\[(\d+)\]$/: the key index of a key table source.
fn key_index(src: &str) -> Option<usize> {
	let d = src.strip_prefix("keys[")?.strip_suffix(']')?;
	(!d.is_empty() && d.chars().all(|c| c.is_ascii_digit())).then(|| d.parse().ok()).flatten()
}

/// User key i and the agent's keys next to it in frame order (no other source's key of ch between) that set ch to the
/// same value: the hold a delta moves. The order is X.keys(ch) when the context has it, else the agent's own keys by
/// frame.
fn held_span(x: Option<&dyn Explain>, user: &JsVal, ch: &str, i: usize) -> Vec<usize> {
	let ks = keys(user);
	let mine = ks[i].get("set").get(ch).clone();
	let held = |j: i64| j >= 0 && same(ks.get(j as usize).map(|k| k.get("set").get(ch)).unwrap_or(&JsVal::Undef), &mine);
	let order: Vec<i64> = match x {
		Some(x) => x.keys(ch).iter().map(|k| key_index(&k.src).map(|v| v as i64).unwrap_or(-1)).collect(),
		None => {
			let mut o: Vec<i64> = (0..ks.len()).filter(|&j| super::seam_b::truthy(ks[j].get("set")) && has_own(ks[j].get("set"), ch) && is_num(ks[j].get("f"))).map(|j| j as i64).collect();
			o.sort_by(|a, b| (key_f(&ks[*a as usize]) - key_f(&ks[*b as usize])).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
			o
		}
	};
	let Some(at) = order.iter().position(|j| *j == i as i64) else { return vec![i] };
	let (mut a, mut b) = (at, at);
	while a > 0 && held(order[a - 1]) {
		a -= 1;
	}
	while b + 1 < order.len() && held(order[b + 1]) {
		b += 1;
	}
	order[a..=b].iter().map(|j| *j as usize).collect()
}

/// /^use\[(\d+)\] (standIdle|walkTo)\b/ on a key source: (index, skill); `exact` asks for "use[i] standIdle" whole.
fn use_src(src: &str) -> Option<(usize, &str)> {
	let rest = src.strip_prefix("use[")?;
	let (d, rest) = rest.split_once("] ")?;
	if d.is_empty() || !d.chars().all(|c| c.is_ascii_digit()) {
		return None;
	}
	for skill in ["standIdle", "walkTo"] {
		if let Some(after) = rest.strip_prefix(skill) {
			if after.chars().next().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_')) {
				return Some((d.parse().ok()?, if skill == "standIdle" { "standIdle" } else { "walkTo" }));
			}
		}
	}
	None
}

fn delta_v(fix: &Fix) -> Option<Vec<f64>> {
	fix.delta.as_ref()?.arr().map(|a| a.iter().map(|x| nn(x, f64::NAN)).collect())
}

/// A standIdle stance moved by the root's sideways delta: /use/<i>/args/at.
fn stand_patch(x: &dyn Explain, user: &JsVal, fix: &Fix, near: Option<&KeyRef>) -> Option<Vec<JsVal>> {
	let near = near?;
	// /^use\[(\d+)\] standIdle$/
	let (i, skill) = use_src(&near.src)?;
	if skill != "standIdle" || near.src != format!("use[{}] standIdle", i) {
		return None;
	}
	let d = delta_v(fix)?;
	let dd = |j: usize| d.get(j).copied().unwrap_or(f64::NAN);
	if fix.channel.as_deref() != Some("root") || jm::hypot2(dd(0), dd(2)) < dd(1).abs() {
		return None;
	}
	let u = user.get("use").get(&i.to_string());
	let root = x.fr(near.f as i64).c.get("root").clone();
	if u.get("skill").str() != Some("standIdle") {
		return None;
	}
	let at: Vec<f64> = match u.get("args").get("at").arr() {
		Some(a) => a.iter().map(|v| nn(v, f64::NAN)).collect(),
		None if super::seam_b::truthy(&root) => vec![nn(root.get("0"), f64::NAN), nn(root.get("2"), f64::NAN)],
		None => return None,
	};
	let n = at.len();
	let value = round4(&JsVal::array(at.iter().enumerate().map(|(j, v)| num(v + if j == 0 { dd(0) } else if j == n - 1 { dd(2) } else { 0.0 })).collect()));
	if !super::seam_b::truthy(u.get("args")) {
		return Some(vec![op("add", format!("/use/{}/args", i), obj(vec![("at", value)]))]);
	}
	Some(vec![op(if has_own(u.get("args"), "at") { "replace" } else { "add" }, format!("/use/{}/args/at", i), value)])
}

/// A walkTo made longer or shorter by the delta along the body's heading at f (None when it is mostly sideways).
fn walk_patch(x: &dyn Explain, user: &JsVal, i: usize, fix: &Fix) -> Option<Vec<JsVal>> {
	let u = user.get("use").get(&i.to_string());
	let a = if u.get("args").is_nullish() { obj(vec![]) } else { u.get("args").clone() };
	let d = delta_v(fix)?;
	let dd = |j: usize| d.get(j).copied().unwrap_or(f64::NAN);
	let h = nn(x.fr(fix.f.unwrap_or(f64::NAN) as i64).c.get("yaw"), 0.0) * std::f64::consts::PI / 180.0;
	let along = dd(0) * jm::sin(h) + dd(2) * jm::cos(h);
	if u.get("skill").str() != Some("walkTo") || (dd(0) * jm::cos(h) - dd(2) * jm::sin(h)).abs() > along.abs() {
		return None;
	}
	let has_args = super::seam_b::truthy(u.get("args"));
	let set = |arg: &str, value: JsVal| {
		Some(vec![if has_args {
			op(if has_own(&a, arg) { "replace" } else { "add" }, format!("/use/{}/args/{}", i, arg), round4(&value))
		} else {
			op("add", format!("/use/{}/args", i), JsVal::object(vec![(arg.to_string(), round4(&value))]))
		}])
	};
	if matches!(a.get("steps"), JsVal::Undef) {
		if let Some(to) = a.get("to").arr() {
			let n = to.len();
			return set("to", JsVal::array(to.iter().enumerate().map(|(j, v)| num(nn(v, f64::NAN) + if j == 0 { dd(0) } else if j == n - 1 { dd(2) } else { 0.0 })).collect()));
		}
	}
	let steps = nn(a.get("steps"), 8.0);
	let arg = if steps <= 2.0 { "firstStep" } else { "step" };
	let now = nn(a.get(arg), if arg == "step" { 0.5 } else { 0.4 });
	let value = now + along / jm::max(1.0, steps - 2.0);
	if steps >= 2.0 && value > 0.05 {
		set(arg, num(value))
	} else {
		None
	}
}

/// The agent's root keys around f (no skill root key between them) moved by the delta's x and z.
fn root_run_patch(x: &dyn Explain, user: &JsVal, fix: &Fix) -> Option<Vec<JsVal>> {
	let list = x.keys("root");
	let mine = |k: &KeyRef| key_index(&k.src).is_some();
	let f = fix.f.unwrap_or(f64::NAN);
	let at = list.iter().rposition(|k| k.f <= f)?;
	if !mine(&list[at]) {
		return None;
	}
	let (mut a, mut b) = (at, at);
	while a > 0 && mine(&list[a - 1]) {
		a -= 1;
	}
	while b + 1 < list.len() && mine(&list[b + 1]) {
		b += 1;
	}
	let d = delta_v(fix)?;
	let dd = |j: usize| d.get(j).copied().unwrap_or(f64::NAN);
	Some(list[a..=b].iter().filter_map(|k| {
		let j = key_index(&k.src)?;
		let r = keys(user).get(j).map(|k| k.get("set").get("root")).unwrap_or(&JsVal::Undef);
		let r = r.arr().filter(|r| r.len() == 3)?;
		let rn = |i: usize| nn(&r[i], f64::NAN);
		Some(op("replace", format!("/keys/{}/set/root", j), round4(&JsVal::array(vec![num(rn(0) + dd(0)), r[1].clone(), num(rn(2) + dd(2))]))))
	}).collect())
}

/// fix.hold: what placed the body at f (the root key at or before it) moves.
fn body_patch(x: Option<&dyn Explain>, user: &JsVal, fix: &Fix) -> Option<Vec<JsVal>> {
	let x = x?;
	fix.delta.as_ref()?.arr()?;
	let prev = x.bracket("root", fix.f.unwrap_or(f64::NAN)).0;
	match prev.as_ref().and_then(|p| use_src(&p.src)) {
		Some((_, "standIdle")) => return stand_patch(x, user, fix, prev.as_ref()),
		Some((i, _)) => return walk_patch(x, user, i, fix),
		None => {}
	}
	let run = if prev.is_some() { root_run_patch(x, user, fix) } else { None };
	run.filter(|r| !r.is_empty())
}

fn channel_patch(x: Option<&dyn Explain>, user: &JsVal, fix: &Fix) -> Option<Vec<JsVal>> {
	let ch = fix.channel.as_deref()?;
	let f = fix.f.filter(|f| f.is_finite())?;
	if fix.hold {
		return body_patch(x, user, fix);
	}
	let to = |v: &JsVal| match &fix.value {
		Some(value) => Some(value.clone()),
		None => moved(v, fix.delta.as_ref()),
	};
	if let Some(i) = user_key(user, ch, f) {
		let span = if fix.delta.is_some() { held_span(x, user, ch, i) } else { vec![i] };
		let mut ops = Vec::new();
		for j in span {
			let value = to(keys(user)[j].get("set").get(ch))?;
			ops.push(op("replace", pointer(&["keys".into(), j.to_string(), "set".into(), ch.into()]), round4(&value)));
		}
		return Some(ops);
	}
	let x = x?;
	let (prev, next) = x.bracket(ch, f);
	let near = match (&prev, &next) {
		(Some(p), _) if f - p.f <= NEAR => prev.as_ref(),
		(_, Some(n)) if n.f - f <= NEAR => next.as_ref(),
		_ => None,
	};
	if fix.delta.is_some() {
		if let Some(stand) = stand_patch(x, user, fix, near) {
			return Some(stand);
		}
	}
	let value = to(x.fr(f as i64).c.get(ch))?;
	Some(vec![op("add", "/keys/-".into(), obj(vec![("f", num(jm::round(f))), ("set", JsVal::object(vec![(ch.to_string(), round4(&value))]))]))])
}

fn path_patch(user: &JsVal, fix: &Fix) -> Option<Vec<JsVal>> {
	let path = fix.path.as_deref().filter(|p| p.starts_with('/'))?;
	let parts = tokens(path);
	let now = value_at(user, &parts);
	let value = match &fix.delta {
		None => fix.value.clone(),
		Some(d) if now.is_none() && path.ends_with("/offset") => Some(d.clone()),
		Some(d) => now.as_ref().and_then(|n| moved(n, Some(d))),
	}?;
	if now.is_some() {
		return Some(vec![op("replace", path.into(), round4(&value))]);
	}
	if value_at(user, &parts[..parts.len() - 1]).is_some() {
		return Some(vec![op("add", path.into(), round4(&value))]);
	}
	// a missing top-level object (spec.fix): add it with the one member
	if parts.len() == 2 && parts[0] == "fix" {
		return Some(vec![op("add", pointer(&parts[..1]), JsVal::object(vec![(parts[1].clone(), round4(&value))]))]);
	}
	None
}

/// JSON.stringify's text of a value as a JSON value (undefined fields left out, undefined in an array as null).
fn json_of(v: &JsVal) -> Option<Value> {
	Some(match v {
		JsVal::Undef => return None,
		JsVal::Null => Value::Null,
		JsVal::Bool(b) => Value::Bool(*b),
		JsVal::Num(n) => Value::Num(*n),
		JsVal::Str(s) => Value::Str(s.clone()),
		JsVal::Arr(a) => Value::Arr(a.iter().map(|x| json_of(x).unwrap_or(Value::Null)).collect()),
		JsVal::Obj(o) => Value::Obj(o.iter().filter_map(|(k, x)| json_of(x).map(|x| (k.clone(), x))).collect()),
		_ => Value::Obj(Vec::new()),
	})
}
pub fn stringify(v: &JsVal) -> String {
	json_of(v).map(|j| j.to_json()).unwrap_or_default()
}

/// The patch for one fix, or None when it does not apply mechanically or changes nothing.
fn patch_of(out: &dyn Out, fix: &Fix, x: Option<&dyn Explain>, user: &JsVal) -> Option<Vec<JsVal>> {
	let patch = match &fix.ops {
		Some(ops) => ops(user),
		None if fix.channel.is_some() => channel_patch(x, user, fix),
		None if fix.path.is_some() => path_patch(user, fix),
		None => None,
	}?;
	match out.apply_patch(user, &patch) {
		Ok(next) if stringify(&next) != stringify(user) => Some(patch),
		_ => None,
	}
}

/// attachPatches(groups, { X, userSpec }): ranked QA groups, each maybe with its unseen fix; X the explain context
/// (qa/explain.js); userSpec None = no patches. A fix the context cannot place (no frame, no key table: a throw in
/// the JS, a panic here) gets no patch.
pub fn attach_patches(out: &dyn Out, groups: &mut [Group], x: Option<&dyn Explain>, user: Option<&JsVal>) {
	let Some(user) = user.filter(|u| matches!(u, JsVal::Obj(_) | JsVal::Arr(_))) else { return };
	for g in groups.iter_mut() {
		let Some(fix) = g.fix.clone() else { continue };
		let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			let patch = patch_of(out, &fix, x, user);
			let more: Vec<Vec<JsVal>> = if patch.is_some() {
				fix.candidates.iter().filter_map(|ops| patch_of(out, &Fix { ops: Some(ops.clone()), ..Fix::default() }, x, user)).collect()
			} else {
				Vec::new()
			};
			(patch, more)
		}));
		if let Ok((patch, more)) = found {
			if patch.is_some() {
				g.patch = patch;
			}
			if more.len() > 1 {
				g.candidates = more;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use super::super::seam_b::st;
	#[test]
	fn pieces() {
		assert_eq!(tokens("/anchors/a~1b/p"), vec!["anchors", "a/b", "p"]);
		assert_eq!(pointer(&["keys".into(), "3".into(), "set".into(), "a/b~".into()]), "/keys/3/set/a~1b~0");
		assert_eq!(round4(&JsVal::array(vec![num(0.123456), num(1.0)])), JsVal::array(vec![num(0.1235), num(1.0)]));
		assert_eq!(moved(&JsVal::array(vec![num(1.0), num(2.0)]), Some(&JsVal::array(vec![num(0.5), num(0.5)]))), Some(JsVal::array(vec![num(1.5), num(2.5)])));
		assert_eq!(moved(&num(1.0), Some(&JsVal::array(vec![num(0.5)]))), None);
		assert_eq!(key_index("keys[12]"), Some(12));
		assert_eq!(key_index("use[1] standIdle"), None);
		assert_eq!(use_src("use[2] walkTo"), Some((2, "walkTo")));
		assert_eq!(use_src("use[2] standIdle (f30)"), Some((2, "standIdle")));
		assert_eq!(use_src("use[2] walkToX"), None);
	}
	#[test]
	fn user_keys() {
		let key = |f: f64, v: f64| obj(vec![("f", num(f)), ("set", obj(vec![("hand_l", JsVal::array(vec![num(v), num(0.0), num(0.0)]))]))]);
		let user = obj(vec![("keys", JsVal::array(vec![key(10.0, 1.0), key(20.0, 1.0), key(31.0, 2.0)]))]);
		assert_eq!(user_key(&user, "hand_l", 21.5), Some(1));
		assert_eq!(user_key(&user, "hand_l", 25.0), None);
		// the hold around key 1 is keys 0 and 1 (key 2 sets another value)
		assert_eq!(held_span(None, &user, "hand_l", 1), vec![0, 1]);
		let fix = Fix::delta("hand_l", 20.0, [0.1, 0.0, 0.0]);
		let ops = channel_patch(None, &user, &fix).unwrap();
		assert_eq!(ops.len(), 2);
		assert_eq!(ops[0].get("path"), &st("/keys/0/set/hand_l"));
		assert_eq!(ops[1].get("value"), &JsVal::array(vec![num(1.1), num(0.0), num(0.0)]));
	}
	#[test]
	fn paths() {
		let user = obj(vec![("anchors", obj(vec![("cup", obj(vec![("p", JsVal::array(vec![num(1.0), num(2.0), num(3.0)]))]))]))]);
		let moved = path_patch(&user, &Fix::path_delta("/anchors/cup/p".into(), [0.1, 0.0, 0.0])).unwrap();
		assert_eq!(moved[0].get("op"), &st("replace"));
		let fix = path_patch(&user, &Fix::path_value("/fix/retime".into(), JsVal::Bool(true))).unwrap();
		assert_eq!(fix[0], op("add", "/fix".into(), obj(vec![("retime", JsVal::Bool(true))])));
		assert!(path_patch(&user, &Fix::path_value("/a/b/c".into(), JsVal::Bool(true))).is_none());
		assert_eq!(stringify(&obj(vec![("a", JsVal::Undef), ("b", num(1.0))])), "{\"b\":1}");
	}
}
