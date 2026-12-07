//! A session end to end through the JSON protocol, measuring through a double (tests/support/double.rs): the
//! observation is delta first and tells each fact once; every number its text tells is the number its fields and
//! the document hold; an error leaves the document; every tx action; patch and delta keep a follower equal to the
//! owner; the kernel block follows a page's edit and says so; the journal brings a session back after a close.

#[path = "support/double.rs"]
mod double;

use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_doc::snapshot;
use cc_kernel::Kernel;

fn call(k: &mut Kernel, method: &str, params: &str) -> Value {
	let line = format!(r#"{{"method":"{method}","session":"s","params":{params}}}"#);
	json::parse(&k.handle(&line)).unwrap()
}
fn result(v: &Value) -> &Value {
	assert_eq!(v.get("ok"), Some(&Value::Bool(true)), "{}", v.to_json());
	v.get("result").unwrap()
}
fn error(v: &Value) -> (&str, Option<f64>, &str) {
	assert_eq!(v.get("ok"), Some(&Value::Bool(false)), "{}", v.to_json());
	let e = v.get("error").unwrap();
	(e.get("code").and_then(Value::as_str).unwrap(), e.get("line").and_then(Value::as_f64), e.get("message").and_then(Value::as_str).unwrap())
}
fn eval(k: &mut Kernel, script: &str) -> Value {
	call(k, "eval", &Value::obj(vec![("script", Value::str(script))]).to_json())
}
fn text(v: &Value) -> String {
	result(v).get("text").and_then(Value::as_str).unwrap().to_string()
}
fn doc(k: &mut Kernel) -> Value {
	result(&call(k, "doc", "{}")).get("document").unwrap().clone()
}
fn revision(k: &mut Kernel) -> f64 {
	result(&call(k, "revision", "{}")).get("revision").and_then(Value::as_f64).unwrap()
}
fn new_kernel() -> Kernel {
	let mut k = double::double_kernel();
	result(&json::parse(&k.handle(r#"{"method":"new","session":"s","params":{"form":"box"}}"#)).unwrap());
	k
}

/// Every number the observation's text tells, checked against its fields and the document (rule 7).
fn check_observation(k: &mut Kernel, obs: &Value) {
	let r = result(obs);
	let t = r.get("text").and_then(Value::as_str).unwrap();
	let lines: Vec<&str> = t.lines().collect();
	let counts = r.get("counts").unwrap();
	let n = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).unwrap() as usize;
	let (things, boxes, people, shots) = (n(counts, "things"), n(counts, "boxes"), n(counts, "people"), n(counts, "shots"));
	let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
	assert!(lines[0].ends_with(&format!("| {} ({}), {}, {}", plural(things, "thing", "things"), plural(boxes, "box", "boxes"), plural(people, "person", "people"), plural(shots, "shot", "shots"))), "{t}");
	// the counts are the document's records the names bind
	let d = Document::from_value(doc(k)).unwrap();
	let block = d.kernel_block();
	assert_eq!(things, block.names.iter().filter(|b| b.kind == "thing").count());
	assert_eq!(people, block.names.iter().filter(|b| b.kind == "person").count());
	assert_eq!(shots, block.names.iter().filter(|b| b.kind == "shot").count());
	let bound_boxes: usize = d.objects().iter().filter(|o| block.names.iter().any(|b| b.id == o.id)).map(|o| o.parts.len()).sum();
	assert_eq!(boxes, bound_boxes, "boxes told = boxes in the bound records");
	for b in &block.names {
		let exists = match b.kind.as_str() {
			"thing" => d.objects().iter().any(|o| o.id == b.id),
			"person" => d.characters().iter().any(|c| c.id == b.id),
			_ => d.shots().iter().any(|s| s.id == b.id),
		};
		assert!(exists, "the name {} binds a record that exists", b.name);
	}
	// the head's delta and unchanged count are the changed fields
	let changed = r.get("changed").unwrap();
	let names = |key: &str| changed.get(key).and_then(Value::as_arr).unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>();
	for (key, mark) in [("added", "+"), ("changed", "~"), ("removed", "-"), ("reframed", "reframed ")] {
		for name in names(key) {
			assert!(lines[0].contains(&format!("{mark}{name}")), "{key} {name} in {t}");
		}
	}
	let same = n(changed, "same");
	assert_eq!(lines[0].contains(&format!("({same} unchanged)")), same > 0, "{t}");
	// one line per new fact, and the counts of earlier ones
	let facts = r.get("facts").and_then(Value::as_arr).unwrap();
	for f in facts {
		let text = f.get("text").and_then(Value::as_str).unwrap();
		assert!(lines.iter().any(|l| l.ends_with(text)), "fact {text} has its line");
	}
	if let (Some(standing), Some(gone)) = (r.get("standing").and_then(Value::as_f64), r.get("gone").and_then(Value::as_f64)) {
		let earlier = format!("{} earlier note{} still stand{}; {} gone", standing, if standing == 1.0 { "" } else { "s" }, if standing == 1.0 { "s" } else { "" }, gone);
		assert!(lines.contains(&earlier.as_str()), "{earlier} in {t}");
	}
	let fact_lines = lines.len() - 1 - r.get("notes").and_then(Value::as_arr).unwrap().len() - r.get("queries").and_then(Value::as_arr).unwrap().len() - r.get("notMeasured").and_then(Value::as_arr).unwrap().len() - usize::from(r.get("standing").is_some());
	assert_eq!(fact_lines, facts.len(), "one text line per new fact: {t}");
}

const SCENE: &str = "table = box(0.7, 0.74, 0.7, at=(-2.8, -0.3), color=wood)\ncup = box(0.08, 0.1, 0.08) | on(table)\nseat = box(0.45, 0.45, 0.45, at=(1, 1))\nana = person(stand, at=(2, -4)) | pin(30, (2, -2.4)) | pin(116, seat, sit, face=0)\nben = person(sit, at=seat, face=180)\ns1 = shot(0, 120, subjects=[ana, ben], size=wide)\ntop = shot(120, 200, eye=(0, 6, -3), look=(0, 0.5, 0), lens=28)";

#[test]
fn the_observation_tells_each_fact_once_and_counts_the_rest() {
	let mut k = new_kernel();
	let first = eval(&mut k, SCENE);
	check_observation(&mut k, &first);
	let r = result(&first);
	let told = r.get("facts").and_then(Value::as_arr).unwrap().len();
	assert!(told >= 4, "the first observation tells every fact: {}", text(&first));
	assert!(!text(&first).contains("clear"), "a clear fact is never told");
	// the same script again: nothing written, nothing new, all standing
	let again = eval(&mut k, SCENE);
	check_observation(&mut k, &again);
	let r = result(&again);
	assert_eq!(r.get("facts").and_then(Value::as_arr).unwrap().len(), 0);
	assert_eq!(r.get("changed").unwrap().get("same").and_then(Value::as_f64), Some(7.0));
	assert_eq!(r.get("gone").and_then(Value::as_f64), Some(0.0));
	assert!(text(&again).starts_with("ok: no change (7 unchanged)"), "{}", text(&again));
	// move the cup up: its fact changes (one new, one gone); shots framed from people are framed again
	let moved = eval(&mut k, "cup = box(0.08, 0.1, 0.08) | on(table, gap=0.2)");
	check_observation(&mut k, &moved);
	let r = result(&moved);
	assert_eq!(r.get("gone").and_then(Value::as_f64), Some(1.0), "{}", text(&moved));
	assert!(text(&moved).contains("~cup") && text(&moved).contains("reframed s1"), "{}", text(&moved));
	// a query names what it asks about
	let q = eval(&mut k, "facts(cup, ana)\ng = gap(table, seat)");
	check_observation(&mut k, &q);
	assert!(text(&q).contains("cup: x ") && text(&q).contains("gap(table, seat) = "), "{}", text(&q));
}

#[test]
fn an_error_anywhere_leaves_the_document_and_names_the_line() {
	let mut k = new_kernel();
	eval(&mut k, SCENE);
	let (before, rev) = (doc(&mut k), revision(&mut k));
	let parse = eval(&mut k, "a = box(1, 1, 1)\nb = box(2, 2, 2)\nc = box(1, 1)");
	let (code, line, message) = error(&parse);
	assert_eq!((code, line), ("SCRIPT", Some(3.0)));
	assert_eq!(message, "a box's depth is a number, not nothing");
	// an error while the records are written: the person's line, after things were written in the same eval
	let write = eval(&mut k, "x = box(1, 1, 1, at=(5, 5))\n\nzed = person(at=(0, 0)) | pin(500, (1, 1))");
	let (code, line, message) = error(&write);
	assert_eq!((code, line), ("SCRIPT", Some(3.0)));
	assert!(message.contains("outside the root path's frames 1-359"), "{message}");
	let overlap = eval(&mut k, "p2 = shot(100, 130, size=wide)");
	let (code, line, message) = error(&overlap);
	assert_eq!((code, line), ("SCRIPT", Some(1.0)));
	assert!(message.contains("shots may not overlap"), "{message}");
	let over = eval(&mut k, "o = shot(250, 300, size=wide, over=travel)");
	assert!(error(&over).2.contains("over=travel is not built for box people yet"));
	assert_eq!((doc(&mut k), revision(&mut k)), (before, rev), "nothing landed");
}

#[test]
fn a_value_past_the_studio_s_limit_lands_clamped_with_a_note_or_is_refused_under_strict() {
	let mut k = new_kernel();
	let soft = eval(&mut k, "low = box(1, 1, 1, at=(0, -0.5, 0))");
	assert!(text(&soft).contains("low: y -0.5 is outside the Studio's limits 0..240; stored as 0"), "{}", text(&soft));
	let strict = call(&mut k, "eval", r#"{"script":"low2 = box(1, 1, 1, at=(0, -0.5, 0))","strict":true}"#);
	assert_eq!(error(&strict).0, "SCRIPT");
}

#[test]
fn every_tx_action_answers_its_shape() {
	let mut k = new_kernel();
	eval(&mut k, "a = box(1, 1, 1)");
	let cp = result(&call(&mut k, "tx", r#"{"action":"checkpoint"}"#)).clone();
	assert_eq!(cp.to_json(), r#"{"name":"cp-1","revision":2,"branch":"main"}"#);
	result(&call(&mut k, "tx", r#"{"action":"checkpoint","name":"before-move"}"#));
	eval(&mut k, "a = a | move(1, 0)");
	let undo = result(&call(&mut k, "tx", r#"{"action":"undo"}"#)).clone();
	assert_eq!((undo.get("revision").and_then(Value::as_f64), undo.get("undone").and_then(Value::as_str)), (Some(4.0), Some("eval")));
	let redo = result(&call(&mut k, "tx", r#"{"action":"redo"}"#)).clone();
	assert_eq!(redo.get("redone").and_then(Value::as_str), Some("eval"));
	let back = result(&call(&mut k, "tx", r#"{"action":"rollback","name":"before-move"}"#)).clone();
	assert_eq!((back.get("revision").and_then(Value::as_f64), back.get("to").and_then(Value::as_str)), (Some(6.0), Some("before-move")));
	assert_eq!(back.get("counts").unwrap().to_json(), r#"{"objects":1,"boxes":1,"people":0,"shots":0,"frames":360}"#);
	result(&call(&mut k, "tx", r#"{"action":"branch","name":"alt"}"#));
	eval(&mut k, "b = box(2, 2, 2)");
	let sw = result(&call(&mut k, "tx", r#"{"action":"switch","name":"main"}"#)).clone();
	assert_eq!((sw.get("branch").and_then(Value::as_str), sw.get("counts").unwrap().get("objects").and_then(Value::as_f64)), (Some("main"), Some(1.0)));
	let list = result(&call(&mut k, "tx", r#"{"action":"list"}"#)).clone();
	assert_eq!(list.to_json(), r#"{"branch":"main","branches":["main","alt"],"checkpoints":[{"name":"cp-1","revision":2,"branch":"main"},{"name":"before-move","revision":2,"branch":"main"}],"undo":3,"redo":0}"#);
	// the names follow the document back: b is not declared on main
	let script = result(&call(&mut k, "inspect", "{}")).get("script").and_then(Value::as_str).unwrap().to_string();
	assert!(script.contains("a = box(1, 1, 1)") && !script.contains("b = box"), "{script}");
}

#[test]
fn patch_and_delta_keep_a_follower_equal_to_the_owner() {
	let mut k = new_kernel();
	let mut follower = Document::from_value(doc(&mut k)).unwrap();
	let mut at = revision(&mut k);
	let steps: Vec<(&str, &str)> = vec![
		("eval", SCENE),
		("patch", r#"{"ops":[{"op":"set","in":"objects","id":"sculpt-k3","fields":{"x":1.5,"rot":90}}]}"#),
		("patch", r##"{"ops":[{"op":"add","in":"objects","record":{"id":"sculpt-page-1","name":"lamp","renderer":"sculpt","x":3,"y":0,"z":3,"rot":0,"recipe":{"version":1,"parts":[{"id":"b1","shape":"box","size":[0.2,1.5,0.2],"position":[0,0.75,0],"rotation":[0,0,0],"color":"#ffffff","roundness":0.1}]}},"before":null}]}"##),
		("patch", r#"{"ops":[{"op":"stage","fields":{"shotAspect":"2.39:1"}},{"op":"project","fields":{"name":"Kitchen"}}]}"#),
		("eval", "cup = cup | move(0.1, 0)\ndel(top)"),
		("patch", r#"{"ops":[{"op":"remove","in":"objects","id":"sculpt-page-1"},{"op":"timeline","frameCount":480}]}"#),
		("tx", r#"{"action":"undo"}"#),
		("tx", r#"{"action":"undo"}"#),
		("patch", r#"{"ops":[{"op":"set","in":"characters","id":"character-k2","fields":{"rot":45}}]}"#),
	];
	for (method, arg) in steps {
		let answer = if method == "eval" { eval(&mut k, arg) } else { call(&mut k, method, arg) };
		result(&answer);
		let delta = result(&call(&mut k, "delta", &format!(r#"{{"since":{at}}}"#))).clone();
		if let Some(whole) = delta.get("document") {
			follower = Document::from_value(whole.clone()).unwrap();
		} else {
			let changes = delta.get("changes").and_then(Value::as_arr).unwrap().iter().map(|c| snapshot::change_from_value(c).unwrap()).collect::<Vec<_>>();
			snapshot::apply(&mut follower, &changes);
		}
		at = delta.get("to").and_then(Value::as_f64).unwrap();
		assert_eq!(follower.root, doc(&mut k), "after {method} {arg}");
	}
	assert_eq!(error(&call(&mut k, "patch", r#"{"base":2,"ops":[{"op":"project","fields":{"name":"x"}}]}"#)).0, "CONFLICT");
	assert_eq!(error(&call(&mut k, "patch", r#"{"ops":[{"op":"set","in":"objects","id":"sculpt-k1","fields":{"id":"other"}}]}"#)).0, "INVALID_ARGUMENT");
	assert_eq!(error(&call(&mut k, "patch", r#"{"ops":[{"op":"add","in":"shots","record":{"id":"shot-x","startFrame":10,"endFrame":20}}]}"#)).0, "INVALID_ARGUMENT", "a shot over another");
	let refused = call(&mut k, "patch", r#"{"ops":[{"op":"project","fields":{"name":"y"}},{"op":"set","in":"objects","id":"sculpt-k1","fields":{"x":999}}]}"#);
	let e = refused.get("error").unwrap();
	assert_eq!((e.get("code").and_then(Value::as_str), e.get("path").and_then(Value::as_str)), (Some("INVALID_ARGUMENT"), Some("$.ops[1]")));
	assert_eq!(doc(&mut k).get("name"), Some(&Value::str("Kitchen")), "all ops of a refused patch are left out");
}

#[test]
fn a_page_edit_of_a_named_record_follows_into_the_declaration_and_is_said() {
	let mut k = new_kernel();
	eval(&mut k, "seat = box(0.45, 0.45, 0.45, at=(1, 1))\nana = person(stand, at=(0, 0))");
	result(&call(&mut k, "patch", r#"{"ops":[{"op":"set","in":"objects","id":"sculpt-k1","fields":{"x":2.5}}]}"#));
	let named = result(&call(&mut k, "inspect", r#"{"name":"seat"}"#)).clone();
	assert_eq!(named.get("edited"), Some(&Value::Bool(true)));
	let script = result(&call(&mut k, "inspect", "{}")).get("script").and_then(Value::as_str).unwrap().to_string();
	assert!(script.contains("seat = box(0.45, 0.45, 0.45, at=(1, 1))  # sculpt-k1 # edited outside the script"), "{script}");
	let d = Document::from_value(doc(&mut k)).unwrap();
	assert_eq!(d.kernel_block().names[0].value.path(&["at", "x"]).and_then(Value::as_f64), Some(2.5), "the declared value follows the record");
	// the old line written again: the script's value is the truth again, and the mark goes
	let again = eval(&mut k, "seat = box(0.45, 0.45, 0.45, at=(1, 1))");
	assert!(text(&again).contains("~seat"), "{}", text(&again));
	assert_eq!(result(&call(&mut k, "inspect", r#"{"name":"seat"}"#)).get("edited"), None);
	// a removed record removes its name
	result(&call(&mut k, "patch", r#"{"ops":[{"op":"remove","in":"characters","id":"character-k1"}]}"#));
	assert_eq!(error(&call(&mut k, "inspect", r#"{"name":"ana"}"#)).0, "NOT_FOUND");
}

#[test]
fn the_first_person_takes_a_box_person_no_name_binds() {
	let mut k = new_kernel();
	result(&call(&mut k, "patch", r#"{"ops":[{"op":"add","in":"characters","record":{"id":"character-page-1","model":"proxy-figure","posture":"stand","x":0,"y":0,"z":0,"rot":0},"before":null}]}"#));
	let obs = eval(&mut k, "ana = person(at=(1, 2))\nbob = person(at=(3, 2))");
	assert!(text(&obs).starts_with("ok: +ana +bob"), "{}", text(&obs));
	let d = Document::from_value(doc(&mut k)).unwrap();
	let ids: Vec<String> = d.characters().iter().map(|c| c.id.clone()).collect();
	assert_eq!(ids, ["character-page-1", "character-k1"]);
	assert_eq!(d.kernel_block().names[0].id, "character-page-1");
}

#[test]
fn a_journal_brings_the_session_back_after_a_close() {
	let dir = std::env::temp_dir().join(format!("cozy-session-journal-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	let dir = dir.to_str().unwrap().to_string();
	let open = format!(r#"{{"method":"new","session":"s","params":{{"form":"box","journal":{}}}}}"#, Value::str(dir.clone()).to_json());
	let mut k = double::double_kernel();
	result(&json::parse(&k.handle(&open)).unwrap());
	eval(&mut k, SCENE);
	result(&call(&mut k, "tx", r#"{"action":"checkpoint","name":"one"}"#));
	eval(&mut k, "cup = cup | move(0.5, 0)");
	result(&call(&mut k, "patch", r#"{"ops":[{"op":"project","fields":{"name":"Kitchen"}}]}"#));
	result(&call(&mut k, "tx", r#"{"action":"branch","name":"alt"}"#));
	eval(&mut k, "extra = box(1, 1, 1, at=(5, 5))");
	result(&call(&mut k, "tx", r#"{"action":"undo"}"#));
	let (d1, r1, l1) = (doc(&mut k), revision(&mut k), result(&call(&mut k, "tx", r#"{"action":"list"}"#)).clone());
	let next = eval(&mut k, SCENE);
	let told_next = result(&next).get("standing").cloned();
	result(&call(&mut k, "tx", r#"{"action":"undo"}"#));
	drop(k);
	// a new process: the same journal directory brings it all back, also what was told
	let mut k2 = double::double_kernel();
	let open2 = format!(r#"{{"method":"open","session":"s","params":{{"journal":{}}}}}"#, Value::str(dir.clone()).to_json());
	result(&json::parse(&k2.handle(&open2)).unwrap());
	result(&call(&mut k2, "tx", r#"{"action":"redo"}"#));
	result(&call(&mut k2, "tx", r#"{"action":"undo"}"#));
	assert_eq!(doc(&mut k2), d1);
	assert_eq!(revision(&mut k2), r1 + 4.0, "two evals' undo and redo and the replayed eval: the revision never goes down");
	let l2 = result(&call(&mut k2, "tx", r#"{"action":"list"}"#)).clone();
	assert_eq!((l2.get("branches"), l2.get("checkpoints")), (l1.get("branches"), l1.get("checkpoints")));
	let again = eval(&mut k2, SCENE);
	assert_eq!(result(&again).get("standing").cloned(), told_next, "the told facts came back with the journal");
	let _ = std::fs::remove_dir_all(&dir);
}
