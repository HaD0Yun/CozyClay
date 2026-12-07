//! Evals one after another give the scene one eval of all their scripts gives: the records every name binds (by script name; ids,
//! counters and the order of records left out), the declared values, vars and defs. Scripts are made by rule from a
//! seed: things, stacked things, people with pins and postures, shots framed and placed, and two later scripts that
//! declare names again, move, delete, change a name's kind, add and remove people a shot names.
//!
//! One thing is left out by the generator and written down as a limit: a person who sits or lies is rested when the
//! person is written, as on the base, so a later eval that changes the set under it leaves its height (the facts say
//! so); a later script here changes no earlier thing when someone sits or lies.
//!
//! Run on the tests' measurement double, and on the kernel's own measurement where it is built.

#[path = "support/double.rs"]
mod double;

use cc_doc::json::{self, Value};
use cc_kernel::Kernel;

struct Rng(u64);
impl Rng {
	fn next(&mut self) -> u64 {
		self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
		self.0 >> 33
	}
	fn below(&mut self, n: u64) -> u64 {
		self.next() % n
	}
	fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
		items[self.below(items.len() as u64) as usize]
	}
	fn chance(&mut self, of: u64) -> bool {
		self.below(of) == 0
	}
	/// A spot on a half-metre grid within 4 m.
	fn spot(&mut self) -> (f64, f64) {
		((self.below(17) as f64) * 0.5 - 4.0, (self.below(17) as f64) * 0.5 - 4.0)
	}
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
	Thing,
	Person,
	Shot,
}

/// The names a script may use and what each is so far, so most statements refer to something that exists.
#[derive(Clone, Default)]
struct Names {
	known: Vec<(String, Kind)>,
	resting: bool,
}
impl Names {
	fn of(&self, kind: Kind) -> Vec<String> {
		self.known.iter().filter(|(_, k)| *k == kind).map(|(n, _)| n.clone()).collect()
	}
	fn set(&mut self, name: &str, kind: Kind) {
		self.known.retain(|(n, _)| n != name);
		self.known.push((name.to_string(), kind));
	}
	fn drop(&mut self, name: &str) {
		self.known.retain(|(n, _)| n != name);
	}
}

fn num(v: f64) -> String {
	cc_doc::json::fmt_number(v)
}

fn thing(rng: &mut Rng, names: &mut Names, name: &str, far: bool) -> String {
	let size = |rng: &mut Rng| rng.pick(&["0.3", "0.45", "0.6", "1", "1.6"]).to_string();
	let (mut x, z) = rng.spot();
	if far {
		x += 34.0;
	}
	let things = names.of(Kind::Thing);
	let mut text = if !things.is_empty() && !far && rng.chance(4) {
		format!("{name} = box({}, {}, {}) | on({})", size(rng), size(rng), size(rng), things[rng.below(things.len() as u64) as usize])
	} else if rng.chance(4) {
		format!("{name} = group(box({}, {}, {}), box(0.2, {}, 0.2, at=(0.4, 0, 0))) | at({}, {})", size(rng), size(rng), size(rng), size(rng), num(x), num(z))
	} else {
		format!("{name} = box({}, {}, {}, at=({}, {}))", size(rng), size(rng), size(rng), num(x), num(z))
	};
	if rng.chance(3) {
		text.push_str(&format!(" | turn({})", rng.pick(&["30", "90", "-45", "180"])));
	}
	if rng.chance(3) {
		text.push_str(&format!(" | color({})", rng.pick(&["red", "wood", "\"#336699\""])));
	}
	names.set(name, Kind::Thing);
	text
}

fn person(rng: &mut Rng, names: &mut Names, name: &str) -> String {
	let posture = rng.pick(&["stand", "stand", "sit", "lie"]);
	let (x, z) = rng.spot();
	// a seat is a thing a later script leaves alone once someone rests (the far ones stay free to change)
	let things: Vec<String> = names.of(Kind::Thing).into_iter().filter(|t| t.starts_with('t')).collect();
	let mut resting = posture != "stand";
	let mut text = if posture == "sit" && !things.is_empty() && rng.chance(2) {
		format!("{name} = person(sit, at={}", things[rng.below(things.len() as u64) as usize])
	} else {
		format!("{name} = person({posture}, at=({}, {})", num(x), num(z))
	};
	if rng.chance(2) {
		text.push_str(&format!(", face={}", rng.pick(&["0", "90", "180", "-90", "45"])));
	}
	if rng.chance(3) {
		text.push_str(&format!(", color={}", rng.pick(&["blue", "red", "green"])));
	}
	text.push(')');
	// pins at least a second apart and at most 1.5 m from the one before (a start at a thing's spot gets none)
	if !text.contains("at=t") {
		let (mut px, mut pz, mut frame) = (x, z, 0u64);
		for _ in 0..rng.below(4) {
			frame += 24 + rng.below(3) * 12;
			px = (px + (rng.below(7) as f64) * 0.5 - 1.5).clamp(-6.0, 6.0);
			pz = (pz + (rng.below(3) as f64) * 0.5 - 0.5).clamp(-6.0, 6.0);
			let held = rng.pick(&["", "", "", ", sit", ", lie", ", stand"]);
			resting |= held == ", sit" || held == ", lie";
			let height = if rng.chance(5) { ", y=0.3" } else { "" };
			let facing = if rng.chance(4) { ", face=90" } else { "" };
			text.push_str(&format!(" | pin({frame}, ({}, {}){held}{facing}{height})", num(px), num(pz)));
		}
	}
	names.resting |= resting;
	names.set(name, Kind::Person);
	text
}

fn shot(rng: &mut Rng, names: &mut Names, name: &str, slot: u64) -> String {
	let people = names.of(Kind::Person);
	let (start, end) = (slot * 60 + rng.below(3) * 10, slot * 60 + 60 - rng.below(3) * 10);
	let mut args = vec![start.to_string(), end.to_string()];
	if !people.is_empty() && !rng.chance(3) {
		let mut chosen: Vec<String> = people.iter().filter(|_| rng.chance(2)).cloned().collect();
		if chosen.is_empty() {
			chosen.push(people[0].clone());
		}
		// now and then a thing among the subjects: it is left out, and said
		if let Some(t) = names.of(Kind::Thing).first().filter(|_| rng.chance(6)) {
			chosen.push(t.clone());
		}
		args.push(format!("subjects=[{}]", chosen.join(", ")));
	}
	if rng.chance(3) {
		let (x, z) = rng.spot();
		args.push(format!("eye=({}, 1.6, {})", num(x), num(z - 9.0)));
		args.push("look=(0, 1, 0)".into());
		args.push(format!("lens={}", rng.pick(&["24", "35", "50"])));
	} else {
		args.push(format!("size={}", rng.pick(&["wide", "medium", "medium_wide", "extreme_wide"])));
		if rng.chance(2) {
			args.push(format!("view={}", rng.pick(&["front", "profile", "front_three_quarter", "back"])));
		}
		if rng.chance(3) {
			args.push(format!("level={}", rng.pick(&["eye", "high", "hip"])));
		}
		if rng.chance(4) {
			args.push("side=right".into());
		}
	}
	let mut text = format!("{name} = shot({})", args.join(", "));
	if text.contains("eye=") && rng.chance(2) {
		text.push_str(&format!(" | key({}, eye=(1, 2, -7))", start + 12));
	}
	names.set(name, Kind::Shot);
	text
}

/// One statement of a script; `second`: the script runs after another one.
fn statement(rng: &mut Rng, names: &mut Names, second: bool, frozen_set: bool) -> String {
	let (things, people, shots) = (names.of(Kind::Thing), names.of(Kind::Person), names.of(Kind::Shot));
	let any = |rng: &mut Rng, list: &[String]| list[rng.below(list.len() as u64) as usize].clone();
	match rng.below(if second { 14 } else { 12 }) {
		0..=2 => {
			let name = format!("t{}", 1 + rng.below(4));
			if frozen_set {
				// the set under a resting person stays: only a new thing, far from everyone
				let name = format!("far{}", 1 + rng.below(3));
				return thing(rng, names, &name, true);
			}
			thing(rng, names, &name, false)
		}
		3..=5 => {
			let name = format!("p{}", 1 + rng.below(3));
			person(rng, names, &name)
		}
		6..=8 if !people.is_empty() => {
			let slot = rng.below(4);
			shot(rng, names, &format!("s{}", slot + 1), slot)
		}
		9 if !things.is_empty() && !frozen_set => {
			let t = any(rng, &things);
			format!("{t} = {t} | move({}, 0)", rng.pick(&["0.5", "-1", "2"]))
		}
		10 | 11 => {
			// delete something; a thing only where the set is not frozen
			let mut pool: Vec<String> = people.iter().chain(shots.iter()).cloned().collect();
			if !frozen_set {
				pool.extend(things.iter().cloned());
			}
			if pool.is_empty() {
				return "k = 2".into();
			}
			let name = any(rng, &pool);
			names.drop(&name);
			format!("del({name})")
		}
		12 if !shots.is_empty() => {
			// a name changes its kind
			let name = any(rng, &shots);
			person(rng, names, &name)
		}
		13 if !people.is_empty() => {
			// a person deleted and declared again in one script, or in the next statement of it
			let name = any(rng, &people);
			let again = person(rng, names, &name);
			format!("del({name})\n{again}")
		}
		_ => format!("k = {}", rng.below(9)),
	}
}

/// Three scripts that run one after another (a name deleted by the second and declared again by the third gets a
/// new record id, which one script alone never does).
fn scripts(seed: u64) -> Vec<String> {
	let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0x5DEECE66D);
	let mut names = Names::default();
	let mut out = vec![(0..4 + rng.below(6)).map(|_| statement(&mut rng, &mut names, false, false)).collect::<Vec<_>>().join("\n")];
	for _ in 0..2 {
		let frozen = names.resting;
		out.push((0..1 + rng.below(5)).map(|_| statement(&mut rng, &mut names, true, frozen)).collect::<Vec<_>>().join("\n"));
	}
	out
}

fn eval(k: &mut Kernel, session: &str, script: &str) -> Value {
	let request = Value::obj(vec![("method", Value::str("eval")), ("session", Value::str(session)), ("params", Value::obj(vec![("script", Value::str(script))]))]).to_json();
	json::parse(&k.handle(&request)).unwrap()
}
fn ok(v: &Value) -> bool {
	v.get("ok") == Some(&Value::Bool(true))
}
fn message(v: &Value) -> String {
	v.path(&["error", "message"]).and_then(Value::as_str).unwrap_or("").to_string()
}

/// The scene by script name: each bound record without its ids (a shot's subjects as names), the declared values,
/// vars, defs and the timeline's length. Records in name order.
fn scene_by_name(k: &mut Kernel, session: &str) -> String {
	let answer = json::parse(&k.handle(&format!(r#"{{"method":"doc","session":"{session}"}}"#))).unwrap();
	let doc = answer.path(&["result", "document"]).unwrap();
	let scene = &doc.path(&["scenes", "scenes"]).and_then(Value::as_arr).unwrap()[0];
	let block = scene.path(&["stage", "kernel"]).cloned().unwrap_or(Value::Obj(vec![]));
	let rows: Vec<Value> = block.get("names").and_then(Value::as_arr).unwrap_or(&[]).to_vec();
	let name_of = |id: &str| rows.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id)).and_then(|r| r.get("name")).and_then(Value::as_str).map(str::to_string);
	fn without_ids(v: &Value) -> Value {
		match v {
			Value::Obj(fields) => Value::Obj(fields.iter().filter(|(key, _)| key != "id").map(|(key, v)| (key.clone(), without_ids(v))).collect()),
			Value::Arr(items) => Value::Arr(items.iter().map(without_ids).collect()),
			other => other.clone(),
		}
	}
	let mut out: Vec<(String, Value)> = Vec::new();
	let mut unbound = 0;
	for path in [&["objects"][..], &["stage", "characters"][..], &["shotDocument", "shots"][..]] {
		for record in scene.path(path).and_then(Value::as_arr).unwrap_or(&[]) {
			let Some(name) = record.get("id").and_then(Value::as_str).and_then(name_of) else {
				unbound += 1;
				continue;
			};
			let mut record = record.clone();
			if let Some(subjects) = record.get("subjectIds").and_then(Value::as_arr) {
				let named = subjects.iter().map(|s| Value::str(s.as_str().and_then(name_of).unwrap_or_else(|| "(gone)".to_string()))).collect();
				record.set("subjectIds", Value::Arr(named));
			}
			out.push((name, without_ids(&record)));
		}
	}
	out.sort_by(|a, b| a.0.cmp(&b.0));
	let mut declared: Vec<(String, Value)> = rows.iter().map(|r| (r.get("name").and_then(Value::as_str).unwrap_or("").to_string(), without_ids(r))).collect();
	declared.sort_by(|a, b| a.0.cmp(&b.0));
	Value::obj(vec![
		("records", Value::Obj(out)),
		("unbound", Value::num(unbound as f64)),
		("declared", Value::Obj(declared)),
		("vars", block.get("vars").cloned().unwrap_or(Value::Null)),
		("macros", block.get("macros").cloned().unwrap_or(Value::Null)),
		// a scene with no shot document is 360 frames long (CONTRACT.md 4.4)
		("frames", scene.path(&["shotDocument", "frameCount"]).cloned().unwrap_or(Value::num(360.0))),
	])
	.to_json_pretty(1)
}

/// What the run found, for the line it prints.
#[derive(Default)]
struct Tally {
	cases: usize,
	first_refused: usize,
	compared: usize,
	both_refused: usize,
	only_whole_refused: usize,
}

fn run(make: fn() -> Kernel, label: &str, seeds: u64) -> Tally {
	let mut tally = Tally::default();
	for seed in 0..seeds {
		let list = scripts(seed);
		let mut k = make();
		let new = |k: &mut Kernel, s: &str| k.handle(&format!(r#"{{"method":"new","session":"{s}","params":{{"form":"box"}}}}"#));
		new(&mut k, "steps");
		tally.cases += 1;
		if !ok(&eval(&mut k, "steps", &list[0])) {
			tally.first_refused += 1;
			continue;
		}
		for upto in 1..list.len() {
			let shown = list[..=upto].join("\n--- next\n");
			let stepped = eval(&mut k, "steps", &list[upto]);
			let session = format!("whole{upto}");
			new(&mut k, &session);
			let whole = eval(&mut k, &session, &list[..=upto].join("\n"));
			match (ok(&stepped), ok(&whole)) {
				(true, true) => {
					tally.compared += 1;
					let (a, b) = (scene_by_name(&mut k, "steps"), scene_by_name(&mut k, &session));
					if a != b {
						// COZY_INCREMENTAL_DUMP=<folder>: the two scenes of the first difference, to read side by side
						if let Ok(dir) = std::env::var("COZY_INCREMENTAL_DUMP") {
							let _ = std::fs::write(format!("{dir}/steps.json"), &a);
							let _ = std::fs::write(format!("{dir}/whole.json"), &b);
						}
						let at = a.lines().zip(b.lines()).enumerate().find(|(_, (x, y))| x != y).map(|(i, (x, y))| format!("line {i}: step by step {x} | in one eval {y}")).unwrap_or_else(|| "one is longer".into());
						panic!("{label}, seed {seed}: {} evals and one eval of the same scripts differ; {at}\n--- scripts\n{shown}", upto + 1);
					}
				}
				(false, false) => {
					// the step is left out of the session (one transaction); what follows is no longer the same scripts
					tally.both_refused += 1;
					break;
				}
				(true, false) => {
					// one eval of all scripts refuses what the steps took: only a shot whose people a later script
					// removed (the shot's line ran while they were there; the eval that removed them said so in a note)
					tally.only_whole_refused += 1;
					assert!(message(&whole).contains("a shot needs at least one person in the scene to frame"), "{label}, seed {seed}: {}\n--- scripts\n{shown}", message(&whole));
					let text = stepped.path(&["result", "text"]).and_then(Value::as_str).unwrap_or("");
					assert!(text.contains("no person to frame"), "{label}, seed {seed}: the eval that took a shot's last person away says so: {text}\n--- scripts\n{shown}");
					break;
				}
				(false, true) => panic!("{label}, seed {seed}: a step refuses what one eval of the scripts takes: {}\n--- scripts\n{shown}", message(&stepped)),
			}
		}
	}
	println!(
		"incremental ({label}): {} script triples, {} with a first script refused, {} prefixes compared and equal, {} steps refused both ways, {} refused only as one eval (a shot whose people a later script removed), 0 refused only step by step",
		tally.cases, tally.first_refused, tally.compared, tally.both_refused, tally.only_whole_refused
	);
	tally
}

#[test]
fn evals_one_after_another_write_what_one_eval_of_all_their_scripts_writes() {
	let tally = run(double::double_kernel, "measurement double", 3000);
	assert!(tally.compared >= 2000, "enough prefixes ran to the comparison: {}", tally.compared);
}

#[test]
fn the_same_on_the_kernel_s_own_measurement() {
	let mut k = Kernel::new();
	k.handle(r#"{"method":"new","session":"probe","params":{"form":"box"}}"#);
	if k.handle(r#"{"method":"eval","session":"probe","params":{"script":"a = person(sit, at=(0, 0))"}}"#).contains(r#""code":"NOT_BUILT""#) {
		println!("incremental (kernel's own measurement): cc-measure is not built in this tree; 0 scripts compared");
		return;
	}
	let tally = run(Kernel::new, "kernel's own measurement", 1500);
	assert!(tally.compared >= 1000, "enough prefixes ran to the comparison: {}", tally.compared);
}
