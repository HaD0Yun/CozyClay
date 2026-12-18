//! Port of `src/motion3/repair.js` (153 lines). C6. Repair: apply the QA patches that make the motion better, round by
//! round. Each round takes the top 3 groups that carry a patch and tries them one at a time. When none is kept, the top
//! 2 groups just past their limit with no patch, or a missed goal, get a small local search (repair_tune.rs); the best
//! candidate is the round's change. A change is kept only when qa/verdict.js compareQa calls it better, else it is
//! undone, so the result is never worse than the spec as sent. A failure local to an arm is tried without moving the
//! body first. A patch tried and not kept is not tried again. A round that keeps nothing ends the repair. No new compile
//! starts after 20 s. A group whose hint has candidate patches gets them all compiled, at most CANDIDATES, and the one
//! with the lowest summed severity stands for its patch. A repair that applied nothing tells the next one (#1116):
//! opts.unless is the groups the character's last such repair faced, and a spec whose own groups are the same is not
//! repaired at all.
use super::edit_lanes::Lanes;
use super::edit_vals::{arr, get, list, obj, s, text, truthy};
use super::repair_tune::tune_candidates;
use cc_doc::json::Value;
use std::collections::BTreeSet;

const TRIES: usize = 3;
const TUNE_GROUPS: usize = 2;
const LIMIT_MS: f64 = 20000.0;
const CANDIDATES: usize = 4;
const MOVED: &str = "the body moved: no change that keeps it in place fixed this arm's failure";

/// What repair reads of a compile: its qa (`result.qa`).
pub trait HasQa {
	fn qa(&self) -> &Value;
	fn qa_mut(&mut self) -> &mut Value;
}

impl HasQa for Value {
	fn qa(&self) -> &Value {
		get(self, "qa")
	}
	fn qa_mut(&mut self) -> &mut Value {
		if self.get("qa").is_none() {
			self.set("qa", Value::Null);
		}
		self.get_mut("qa").unwrap()
	}
}

fn groups_of<R: HasQa>(r: &R) -> &[Value] {
	arr(get(r.qa(), "groups"))
}
fn total_of<R: HasQa>(r: &R) -> f64 {
	groups_of(r).iter().map(|g| get(g, "severity").as_f64().unwrap_or(0.0)).sum()
}
fn failed_of<R: HasQa>(r: &R) -> usize {
	arr(get(r.qa(), "goals")).iter().filter(|g| !truthy(get(g, "ok"))).count()
}

/// ARM_PART = /^(hand|farm|uarm)_[lr]\b|^(Left|Right)(Arm|ForeArm|Hand)/
fn arm_part(subject: &str) -> bool {
	for p in ["hand_", "farm_", "uarm_"] {
		if let Some(rest) = subject.strip_prefix(p) {
			let mut c = rest.chars();
			if matches!(c.next(), Some('l') | Some('r')) && c.next().is_none_or(|x| !(x.is_alphanumeric() || x == '_')) {
				return true;
			}
		}
	}
	for side in ["Left", "Right"] {
		if let Some(rest) = subject.strip_prefix(side) {
			if rest.starts_with("Arm") || rest.starts_with("ForeArm") || rest.starts_with("Hand") {
				return true;
			}
		}
	}
	false
}

/// A failure of one arm: its reach, wrist or elbow, or a hand, forearm or upper arm into something.
fn arm_local(g: &Value) -> bool {
	let kind = text(get(g, "kind"));
	let subject = text(get(g, "subject"));
	(kind == "REACH" && (subject == "arm_miss_l" || subject == "arm_miss_r")) || kind == "WRIST" || kind == "ELBOW" || (["BODY", "FACE", "COLLIDE", "POP", "ACC", "SPEED", "FLIP"].contains(&kind.as_str()) && arm_part(&subject))
}

/// `^/use/\d+/args(/(at|step|firstStep|to))?$`
fn use_args_path(path: &str) -> Option<bool> {
	let rest = path.strip_prefix("/use/")?;
	let d: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
	if d.is_empty() {
		return None;
	}
	let rest = rest[d.len()..].strip_prefix("/args")?;
	if rest.is_empty() {
		return Some(true);
	}
	["/at", "/step", "/firstStep", "/to"].contains(&rest).then_some(false)
}

/// A patch that moves where the body stands: a stance, a walk's length or end, a root key.
fn moves_body(patch: &[Value]) -> bool {
	patch.iter().any(|o| {
		let path = text(get(o, "path"));
		let value = get(o, "value");
		let args = match use_args_path(&path) {
			Some(true) => ["at", "step", "firstStep", "to"].iter().any(|k| value.get(k).is_some()),
			Some(false) => true,
			None => false,
		};
		let root_key = path.strip_prefix("/keys/").and_then(|r| r.strip_suffix("/set/root")).is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
		args || root_key || (path == "/keys/-" && get(value, "set").get("root").is_some())
	})
}

/// True when two lists of group keys hold the same keys, as many times each.
fn same_keys(a: &[String], b: &[String]) -> bool {
	let (mut a, mut b) = (a.to_vec(), b.to_vec());
	a.sort_by(|x, y| x.encode_utf16().cmp(y.encode_utf16()));
	b.sort_by(|x, y| x.encode_utf16().cmp(y.encode_utf16()));
	a == b
}
fn skipped_say(n: usize) -> String {
	format!("skipped: the last repair of this character applied nothing to these same {n} problem group{} (code and part); send repair: {{ rounds }} to run it anyway", if n == 1 { "" } else { "s" })
}

/// repairSpec's options: rounds 1..8 (default 4); limit_ms, the wall-clock stop (default 20 s); unless, the groupKeys a
/// repair of this character that applied nothing faced.
#[derive(Clone, Debug, Default)]
pub struct RepairOpts {
	pub rounds: Option<Value>,
	pub limit_ms: Option<f64>,
	pub unless: Option<Vec<String>>,
}

/// `repairSpec`'s answer: the spec kept, its compile and { rounds, compiles, applied, rejected, faced, skipped? }.
pub struct Repaired<R> {
	pub spec: Value,
	pub result: R,
	pub repair: Value,
}

/// `repairSpec(spec, opts, compile)`: compile maps a spec to its pipeline result (qa.groups[i].patch).
pub fn repair_spec<L: Lanes, R: HasQa>(l: &L, spec: &Value, opts: &RepairOpts, compile: &mut dyn FnMut(&Value) -> Result<R, String>) -> Result<Repaired<R>, String> {
	let rounds_asked = match &opts.rounds {
		None | Some(Value::Null) => 4.0,
		Some(v) => super::edit_vals::finite(v).or_else(|| v.as_str().and_then(|x| x.trim().parse().ok())).unwrap_or(f64::NAN),
	};
	let r = crate::math::round(rounds_asked);
	let want = crate::math::min(8.0, crate::math::max(1.0, if r == 0.0 || r.is_nan() { 4.0 } else { r })) as usize;
	let t0 = l.now_ms();
	let limit = opts.limit_ms.filter(|x| *x > 0.0).unwrap_or(LIMIT_MS);
	let late = || l.now_ms() - t0 >= limit;
	let mut current = spec.clone();
	let mut result = compile(spec)?;
	let (mut compiles, mut rejected, mut rounds) = (1usize, 0usize, 0usize);
	let faced: Vec<String> = groups_of(&result).iter().map(|g| l.group_key(g)).collect();
	let faced_v = || list(faced.iter().map(|k| s(k.clone())).collect());
	if !faced.is_empty() && opts.unless.as_ref().is_some_and(|u| same_keys(&faced, u)) {
		// the hints' patches are the ones that repair tried and refused: none is compiled again or offered
		if let Some(Value::Arr(groups)) = result.qa_mut().get_mut("groups") {
			for g in groups {
				g.remove("patch");
			}
		}
		let repair = obj(vec![("rounds", Value::Num(0.0)), ("compiles", Value::Num(1.0)), ("applied", list(Vec::new())), ("rejected", Value::Num(0.0)), ("faced", faced_v()), ("skipped", s(skipped_say(faced.len())))]);
		return Ok(Repaired { spec: spec.clone(), result, repair });
	}
	let better = |a: &R, b: &R| truthy(get(&l.compare_qa(a.qa(), b.qa()), "better"));
	let group_in = |r: &R, key: &str| groups_of(r).iter().find(|g| l.group_key(g) == key).cloned();
	let mut refused: BTreeSet<String> = BTreeSet::new();
	let mut applied: Vec<Value> = Vec::new();
	// compiles current + patch; None (counted as rejected) when the patch or the spec fails
	let attempt = |current: &Value, patch: &Value, compiles: &mut usize, rejected: &mut usize, compile: &mut dyn FnMut(&Value) -> Result<R, String>| -> Option<(Value, R)> {
		let next = match l.apply_patch(current, patch) {
			Ok(n) => n,
			Err(_) => {
				*rejected += 1;
				return None;
			}
		};
		*compiles += 1;
		match compile(&next) {
			Ok(r) => Some((next, r)),
			Err(_) => {
				*rejected += 1;
				None
			}
		}
	};
	let keep = |g: &Value, key: &str, patch: &Value, next: Value, r: R, applied: &mut Vec<Value>, current: &mut Value, result: &mut R| {
		let moved = arm_local(g) && moves_body(arr(patch));
		let after = group_in(&r, key).map(|x| get(&x, "severity").clone()).unwrap_or(Value::Num(0.0));
		let after = if after.is_null() { Value::Num(0.0) } else { after };
		let mut e = vec![("kind", get(g, "kind").clone()), ("subject", get(g, "subject").clone()), ("patch", patch.clone()), ("severity", list(vec![get(g, "severity").clone(), after]))];
		if moved {
			e.push(("movedBody", s(MOVED)));
		}
		applied.push(obj(e));
		*current = next;
		*result = r;
	};
	while rounds < want && !late() {
		// a patch already tried and not kept is not tried again: the groups after it get their turn
		let keys: Vec<String> = groups_of(&result).iter().filter(|g| truthy(get(g, "patch")) && !refused.contains(&get(g, "patch").to_json())).take(TRIES).map(|g| l.group_key(g)).collect();
		let near: Vec<String> = groups_of(&result).iter().filter(|g| !tune_candidates(l, g, &current).is_empty()).take(TUNE_GROUPS).map(|g| l.group_key(g)).collect();
		if keys.is_empty() && near.is_empty() {
			break;
		}
		rounds += 1;
		let mut kept = 0;
		let mut deferred = Vec::new();
		// g's patch compiled, or of its candidates ranked by summed severity the first that better() keeps; with none
		// kept, the cheapest (the caller refuses it); None when none compiles
		let cheapest = |g: &Value, current: &Value, result: &R, compiles: &mut usize, rejected: &mut usize, compile: &mut dyn FnMut(&Value) -> Result<R, String>| -> Option<(Value, R, Value)> {
			let mut tried: Vec<(Value, R, Value)> = Vec::new();
			let candidates: Vec<Value> = match g.get("candidates") {
				Some(Value::Arr(c)) => c.clone(),
				_ => vec![get(g, "patch").clone()],
			};
			for patch in candidates.into_iter().take(CANDIDATES) {
				if !tried.is_empty() && late() {
					break;
				}
				let Some((next, r)) = attempt(current, &patch, compiles, rejected, compile) else { continue };
				let stop = total_of(&r) == 0.0 && failed_of(&r) == 0 && better(&r, result);
				tried.push((next, r, patch));
				if stop {
					break;
				}
			}
			tried.sort_by(|a, b| total_of(&a.1).partial_cmp(&total_of(&b.1)).unwrap_or(std::cmp::Ordering::Equal));
			let pick = tried.iter().position(|t| better(&t.1, result)).or(if tried.is_empty() { None } else { Some(0) });
			*rejected += tried.len() - pick.map(|_| 1).unwrap_or(0);
			pick.map(|i| tried.swap_remove(i))
		};
		for key in &keys {
			let Some(g) = group_in(&result, key) else { continue };
			if !truthy(get(&g, "patch")) || late() {
				continue;
			}
			// an arm's failure whose patch moves the body waits until nothing else is kept this round
			if arm_local(&g) && moves_body(arr(get(&g, "patch"))) {
				deferred.push(key.clone());
				continue;
			}
			match cheapest(&g, &current, &result, &mut compiles, &mut rejected, compile) {
				Some((next, r, patch)) if better(&r, &result) => {
					keep(&g, key, &patch, next, r, &mut applied, &mut current, &mut result);
					kept += 1;
				}
				t => {
					refused.insert(get(&g, "patch").to_json());
					if t.is_some() {
						rejected += 1;
					}
				}
			}
		}
		if kept == 0 {
			for key in &near {
				let Some(g) = group_in(&result, key) else { continue };
				if late() {
					continue;
				}
				// the tune candidates; an arm's failure tries those that keep the body in place first
				let all = tune_candidates(l, &g, &current);
				let lists: Vec<Vec<Value>> = if arm_local(&g) {
					vec![all.iter().filter(|p| !moves_body(p)).map(|p| Value::Arr(p.clone())).collect(), all.iter().filter(|p| moves_body(p)).map(|p| Value::Arr(p.clone())).collect()]
				} else {
					vec![all.iter().map(|p| Value::Arr(p.clone())).collect()]
				};
				let mut done = false;
				for patches in lists {
					// the best of the patches for group g; true when one is kept
					let mut top: Option<(Value, R, Value)> = None;
					for patch in patches {
						if late() {
							break;
						}
						let Some((next, r)) = attempt(&current, &patch, &mut compiles, &mut rejected, compile) else { continue };
						let is_better = match &top {
							Some(t) => better(&r, &t.1),
							None => better(&r, &result),
						};
						if is_better {
							if top.is_some() {
								rejected += 1;
							}
							top = Some((next, r, patch));
						} else {
							rejected += 1;
						}
						if top.as_ref().is_some_and(|t| total_of(&t.1) == 0.0 && failed_of(&t.1) == 0) {
							break;
						}
					}
					if let Some((next, r, patch)) = top {
						keep(&g, key, &patch, next, r, &mut applied, &mut current, &mut result);
						done = true;
						break;
					}
				}
				if done {
					kept += 1;
					break;
				}
			}
		}
		if kept == 0 {
			for key in &deferred {
				let Some(g) = group_in(&result, key) else { continue };
				if !truthy(get(&g, "patch")) || late() {
					continue;
				}
				match cheapest(&g, &current, &result, &mut compiles, &mut rejected, compile) {
					Some((next, r, patch)) if better(&r, &result) => {
						keep(&g, key, &patch, next, r, &mut applied, &mut current, &mut result);
						kept += 1;
						break;
					}
					t => {
						refused.insert(get(&g, "patch").to_json());
						if t.is_some() {
							rejected += 1;
						}
					}
				}
			}
		}
		if kept == 0 {
			break;
		}
	}
	let repair = obj(vec![("rounds", Value::Num(rounds as f64)), ("compiles", Value::Num(compiles as f64)), ("applied", list(applied)), ("rejected", Value::Num(rejected as f64)), ("faced", faced_v())]);
	Ok(Repaired { spec: current, result, repair })
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn arm_failures_and_body_moves() {
		assert!(arm_local(&parse(r#"{"kind":"REACH","subject":"arm_miss_l"}"#).unwrap()));
		assert!(arm_local(&parse(r#"{"kind":"COLLIDE","subject":"hand_l into table"}"#).unwrap()));
		assert!(arm_local(&parse(r#"{"kind":"POP","subject":"LeftForeArm"}"#).unwrap()));
		assert!(!arm_local(&parse(r#"{"kind":"POP","subject":"hand_lx"}"#).unwrap()));
		assert!(!arm_local(&parse(r#"{"kind":"SLIDE","subject":"foot_l"}"#).unwrap()));
		let p = |t: &str| arr(&parse(t).unwrap()).to_vec();
		assert!(moves_body(&p(r#"[{"op":"replace","path":"/use/0/args/step","value":0.4}]"#)));
		assert!(moves_body(&p(r#"[{"op":"add","path":"/use/0/args","value":{"to":[1,0,0]}}]"#)));
		assert!(!moves_body(&p(r#"[{"op":"add","path":"/use/0/args","value":{"lift":0.1}}]"#)));
		assert!(moves_body(&p(r#"[{"op":"replace","path":"/keys/3/set/root","value":[0,1,0]}]"#)));
		assert!(moves_body(&p(r#"[{"op":"add","path":"/keys/-","value":{"f":3,"set":{"root":[0,1,0]}}}]"#)));
		assert!(!moves_body(&p(r#"[{"op":"replace","path":"/keys/3/set/spine_pitch","value":4}]"#)));
		assert!(same_keys(&["a".into(), "b".into(), "a".into()], &["a".into(), "a".into(), "b".into()]));
		assert_eq!(skipped_say(1), "skipped: the last repair of this character applied nothing to these same 1 problem group (code and part); send repair: { rounds } to run it anyway");
	}
}
