//! src/motion3/hint-check.js. C6. A hint's patch is offered only when it was compiled and helped. The logs: a patch
//! applied as sent made the take worse 49% of the time (better 40%), and the agent spent compiles finding that out. So
//! the first CHECKED groups that carry a patch (qa.groups order) each get one compile of the spec with their patch, and
//! the patch stays on the group only when its own group gets lower and qa/verdict.js compareQa calls the whole result
//! better (no goal lost, no more problems, nothing that got worse costs more than half of what got better); the group
//! then says what it measured (patchChecked). Otherwise the patch is taken off and patchTried says what it did; the
//! hint's words stay. A patch past the first CHECKED is not compiled and not offered. A spec repair or an earlier check
//! already compiled is not compiled again (`compile` may answer from its cache).
use super::edit_lanes::Lanes;
use super::edit_vals::{arr, get, round, text, truthy};
use super::jsv::slice16;
use cc_doc::json::Value;

const CHECKED: usize = 2;
fn r2(x: f64) -> f64 {
	round(x * 100.0) / 100.0
}

/// The three calls hint-check.js makes into the other motion3 modules: json-patch.js applyPatch, qa/severity.js
/// groupKey and qa/verdict.js compareQa (on QA answers as JSON). Every `Lanes` has them.
pub trait HintLanes {
	fn apply_patch(&self, doc: &Value, patch: &Value) -> Result<Value, String>;
	fn group_key(&self, g: &Value) -> String;
	fn compare_qa(&self, next: &Value, base: &Value) -> Value;
}

impl<L: Lanes> HintLanes for L {
	fn apply_patch(&self, doc: &Value, patch: &Value) -> Result<Value, String> {
		Lanes::apply_patch(self, doc, patch)
	}
	fn group_key(&self, g: &Value) -> String {
		Lanes::group_key(self, g)
	}
	fn compare_qa(&self, next: &Value, base: &Value) -> Value {
		Lanes::compare_qa(self, next, base)
	}
}

/// qa/verdict.js `severityIn(qa, key)`: the summed severity of the groups with key `key` (0 when it is gone).
fn severity_in<H: HintLanes + ?Sized>(h: &H, qa: &Value, key: &str) -> f64 {
	arr(get(qa, "groups")).iter().filter(|g| h.group_key(g) == key).fold(0.0, |s, g| s + get(g, "severity").as_f64().unwrap_or(0.0))
}

/// What `compile` answers for a patched spec: its QA (Ok(Some)), out of time (Ok(None): the patch is dropped), or the
/// error it threw.
pub type HintCompile<'a> = dyn FnMut(&Value) -> Result<Option<Value>, String> + 'a;

/// `checkHints(spec, qa, compile)` -> qa, its groups changed in place. spec: the spec the patches address (qa's own);
/// qa: runMotionQa's answer for spec; compile: spec -> its qa, None when it is out of time.
pub fn check_hints<H: HintLanes + ?Sized>(h: &H, spec: &Value, qa: &mut Value, compile: &mut HintCompile) {
	let base = qa.clone();
	let Some(Value::Arr(groups)) = qa.get_mut("groups") else { return };
	let mut n = 0;
	for g in groups.iter_mut() {
		if !truthy(get(g, "patch")) {
			continue;
		}
		if n >= CHECKED {
			g.remove("patch");
			continue;
		}
		n += 1;
		let key = h.group_key(g);
		let patch = get(g, "patch").clone();
		let next = match h.apply_patch(spec, &patch).and_then(|s| compile(&s)) {
			Ok(next) => next,
			Err(e) => Some(Value::obj(vec![("error", Value::str(slice16(&e, 160)))])),
		};
		let tried = arr(&patch).iter().map(|o| format!("{} {}", text(get(o, "op")), text(get(o, "path")))).collect::<Vec<_>>().join(", ");
		g.remove("patch");
		// None: the compile had used its time (compile-job.js HINT_LIMIT_MS), so the patch is not compiled and not offered
		let Some(next) = next else {
			g.set("patchTried", Value::str(format!("{tried}: not compiled (the compile had used its time)")));
			continue;
		};
		if truthy(get(&next, "error")) || !truthy(get(&next, "groups")) {
			let why = match get(&next, "error") {
				Value::Null => "no QA".to_string(),
				e => text(e),
			};
			g.set("patchTried", Value::str(format!("{tried}: does not compile ({why})")));
			continue;
		}
		let own = [r2(severity_in(h, &base, &key)), r2(severity_in(h, &next, &key))];
		let v = h.compare_qa(&next, &base);
		if own[1] < own[0] && truthy(get(&v, "better")) {
			g.set("patch", patch);
			g.set("patchChecked", Value::obj(vec![("severity", Value::Arr(own.iter().map(|x| Value::Num(*x)).collect())), ("total", get(&v, "sev").clone()), ("problems", get(&v, "problems").clone())]));
			continue;
		}
		let why = if !(own[1] < own[0]) { format!("this group {} -> {}", super::edit_vals::num_text(own[0]), super::edit_vals::num_text(own[1])) } else { text(get(&v, "why")) };
		let problems = get(&v, "problems");
		let tail = if why.starts_with("problems") { String::new() } else { format!("; problems {} -> {}", text(super::edit_vals::at(problems, 0)), text(super::edit_vals::at(problems, 1))) };
		g.set("patchTried", Value::str(format!("{tried}: compiled, did not help ({why}{tail})")));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	/// applyPatch as the real port does it, groupKey as kind + subject, compareQa: better when the summed severity drops.
	struct H;
	impl HintLanes for H {
		fn apply_patch(&self, doc: &Value, patch: &Value) -> Result<Value, String> {
			crate::v3::json_patch::apply_patch(doc, patch, None)
		}
		fn group_key(&self, g: &Value) -> String {
			format!("{} {}", text(get(g, "kind")), text(get(g, "subject")))
		}
		fn compare_qa(&self, next: &Value, base: &Value) -> Value {
			let sev = |q: &Value| arr(get(q, "groups")).iter().fold(0.0, |s, g| s + get(g, "severity").as_f64().unwrap_or(0.0));
			let (a, b) = (sev(base), sev(next));
			let pr = |q: &Value| Value::Num(arr(get(q, "groups")).len() as f64);
			let why = if b < a { "" } else { "summed severity up" };
			Value::obj(vec![("better", Value::Bool(why.is_empty())), ("why", Value::str(why)), ("sev", Value::Arr(vec![Value::Num(a), Value::Num(b)])), ("problems", Value::Arr(vec![pr(base), pr(next)]))])
		}
	}

	#[test]
	fn a_patch_stays_only_when_it_helped() {
		let spec = parse(r#"{"a":1}"#).unwrap();
		let mut qa = parse(r#"{"groups":[{"kind":"REACH","subject":"x","severity":10,"patch":[{"op":"replace","path":"/a","value":2}]},{"kind":"FLOOR","subject":"y","severity":5,"patch":[{"op":"replace","path":"/a","value":3}]},{"kind":"SELF","subject":"z","severity":1,"patch":[{"op":"replace","path":"/a","value":4}]}]}"#).unwrap();
		let mut compile = |s: &Value| -> Result<Option<Value>, String> {
			Ok(Some(match get(s, "a").as_f64() {
				Some(x) if x == 2.0 => parse(r#"{"groups":[{"kind":"FLOOR","subject":"y","severity":5}]}"#).unwrap(),
				_ => parse(r#"{"groups":[{"kind":"REACH","subject":"x","severity":10},{"kind":"FLOOR","subject":"y","severity":6}]}"#).unwrap(),
			}))
		};
		check_hints(&H, &spec, &mut qa, &mut compile);
		let g = arr(get(&qa, "groups"));
		assert_eq!(get(&g[0], "patchChecked").to_json(), r#"{"severity":[10,0],"total":[16,5],"problems":[3,1]}"#);
		assert!(g[0].get("patch").is_some());
		assert_eq!(get(&g[1], "patchTried"), &Value::str("replace /a: compiled, did not help (this group 5 -> 6; problems 3 -> 2)"));
		assert!(g[1].get("patch").is_none());
		assert!(g[2].get("patch").is_none() && g[2].get("patchTried").is_none());
	}

	#[test]
	fn a_patch_out_of_time_or_failing_is_told() {
		let spec = parse(r#"{"a":1}"#).unwrap();
		let mut qa = parse(r#"{"groups":[{"kind":"A","subject":"x","severity":1,"patch":[{"op":"replace","path":"/a","value":2}]},{"kind":"B","subject":"y","severity":1,"patch":[{"op":"replace","path":"/nope/x","value":3}]}]}"#).unwrap();
		let mut compile = |_: &Value| -> Result<Option<Value>, String> { Ok(None) };
		check_hints(&H, &spec, &mut qa, &mut compile);
		let g = arr(get(&qa, "groups"));
		assert_eq!(get(&g[0], "patchTried"), &Value::str("replace /a: not compiled (the compile had used its time)"));
		assert!(text(get(&g[1], "patchTried")).starts_with("replace /nope/x: does not compile ("));
		let mut qa = parse(r#"{"groups":[{"kind":"A","subject":"x","severity":1,"patch":[{"op":"replace","path":"/a","value":2}]}]}"#).unwrap();
		let mut compile = |_: &Value| -> Result<Option<Value>, String> { Ok(Some(parse(r#"{"ok":true}"#).unwrap())) };
		check_hints(&H, &spec, &mut qa, &mut compile);
		assert_eq!(get(&arr(get(&qa, "groups"))[0], "patchTried"), &Value::str("replace /a: does not compile (no QA)"));
	}
}
