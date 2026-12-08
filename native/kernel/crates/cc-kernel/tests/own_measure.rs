//! The session on the kernel's own measurement (cc-measure through `Kernel::new()`, no double): each fixture
//! script evaluated in a new session gives the fixture's document (rest heights and framing now measured by the
//! kernel, not recorded), an observation whose every number is its fields' and the document's, and the person
//! notes in the base's own form: for each fact the base's page measured, the same line, or a fact of the same kind
//! for the same person over frames that meet (each of those is printed).
//!
//! In a tree where cc-measure is not built, nothing here can be compared: the test says so in its output and
//! passes without a claim. Where it is built, it runs.

#[path = "support/calls.rs"]
mod calls;
#[path = "../../cc-lang/tests/support/comparable.rs"]
mod comparable;

use calls::*;
use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_kernel::Kernel;
use comparable::comparable;

const FIXTURES: [&str; 7] = ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap", "06-human-carried", "07-empty"];

fn read(path: &str) -> String {
	std::fs::read_to_string(format!("{}/../../fixtures/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn new_kernel() -> Kernel {
	let mut k = Kernel::new();
	result(&json::parse(&k.handle(r#"{"method":"new","session":"s","params":{"form":"box"}}"#)).unwrap());
	k
}

/// Whether this tree's cc-measure answers: a sitting person needs a rest height.
fn built() -> bool {
	let mut k = new_kernel();
	let answer = eval(&mut k, "a = person(sit, at=(0, 0))");
	answer.path(&["error", "code"]).and_then(Value::as_str) != Some("NOT_BUILT")
}

/// `text` with each of the base's record ids written as the kernel's id of the same name (whole ids only: the
/// base's `sculpt` and `sculpt-2` are two ids).
fn with_ids(text: &str, ids: &[(String, String)]) -> String {
	let mut ids = ids.to_vec();
	ids.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
	let mut out = String::new();
	let mut rest = text;
	'text: while !rest.is_empty() {
		let boundary = out.chars().last().map(|c| !(c.is_ascii_alphanumeric() || c == '-')).unwrap_or(true);
		if boundary {
			for (from, to) in &ids {
				if let Some(after) = rest.strip_prefix(from.as_str()) {
					if !after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-') {
						out.push_str(to);
						rest = after;
						continue 'text;
					}
				}
			}
		}
		let c = rest.chars().next().unwrap();
		out.push(c);
		rest = &rest[c.len_utf8()..];
	}
	out
}

#[test]
fn each_fixture_script_builds_the_fixture_s_document_and_tells_its_facts() {
	if !built() {
		println!("own measurement: cc-measure is not built in this tree; 0 fixtures compared");
		return;
	}
	let (mut base_lines, mut same_lines, mut told) = (0, 0, 0);
	let mut other: Vec<String> = Vec::new();
	for name in FIXTURES {
		let want = Document::parse(&read(&format!("{name}.cclayproject"))).unwrap();
		let mut want_value = want.clone();
		let mut k = new_kernel();
		if name == "06-human-carried" {
			// the rig character the base put in the stage before the script ran reaches the kernel as a page's patch;
			// the unknown fields a later Studio wrote are the document's, not the script's
			let rig = want.scene().unwrap().path(&["stage", "characters"]).unwrap().as_arr().unwrap()[0].clone();
			let patch = Value::obj(vec![("ops", Value::Arr(vec![Value::obj(vec![("op", Value::str("add")), ("in", Value::str("characters")), ("record", rig), ("before", Value::Null)])]))]);
			result(&call(&mut k, "patch", &patch.to_json()));
			want_value.root.remove("futureField");
			let scene = want_value.scene_mut().unwrap();
			scene.get_mut("stage").unwrap().remove("unknownStageField");
			scene.get_mut("objects").unwrap().as_arr_mut().unwrap()[0].remove("unknownObjectField");
		}
		let script = read(&format!("scripts/{name}.script"));
		let first = eval(&mut k, &script);
		check_observation(&mut k, &first);
		let got = Document::from_value(doc(&mut k)).unwrap();
		let (g, w) = (comparable(&got).to_json_pretty(1), comparable(&want_value).to_json_pretty(1));
		if g != w {
			let at = g.lines().zip(w.lines()).enumerate().find(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("line {i}: kernel {a} | fixture {b}")).unwrap_or_default();
			panic!("{name}: the document differs from the fixture's; {at}");
		}
		// the first observation tells every fact the kernel measures, but a person's "clear"
		let all = result(&call(&mut k, "measure", "{}")).get("facts").and_then(Value::as_arr).unwrap().to_vec();
		let tellable = all.iter().filter(|f| f.get("kind").and_then(Value::as_str) != Some("clear")).count();
		let facts = result(&first).get("facts").and_then(Value::as_arr).unwrap().to_vec();
		assert_eq!(facts.len(), tellable, "{name}: the first observation tells every fact");
		told += facts.len();
		// the same script again: nothing written, nothing new, nothing gone
		let again = eval(&mut k, &script);
		check_observation(&mut k, &again);
		let r = result(&again);
		assert_eq!((r.get("facts").and_then(Value::as_arr).unwrap().len(), r.get("gone").and_then(Value::as_f64)), (0, Some(0.0)), "{name}: {}", text(&again));
		assert_eq!(Document::from_value(doc(&mut k)).unwrap(), got, "{name}: a second eval of the same script writes nothing");

		// the person notes in the base's form: `<name> f<first>-<last> <text>` for each fact the base's page measured
		// (bin/agent/box-script-tools.mjs factLine), the base's ids written as the kernel's
		let recorded = json::parse(&read(&format!("{name}.facts.json"))).unwrap();
		let block = got.kernel_block();
		let base_ids: Vec<(String, String)> = recorded.get("names").and_then(Value::as_obj).unwrap_or(&[]).iter().filter_map(|(n, id)| Some((id.as_str()?.to_string(), block.names.iter().find(|b| &b.name == n)?.id.clone()))).collect();
		let lines: Vec<String> = text(&first).lines().map(str::to_string).collect();
		for (base_id, list) in recorded.get("people").and_then(Value::as_obj).unwrap_or(&[]) {
			let Some(binding) = block.names.iter().find(|b| base_ids.iter().any(|(from, to)| from == base_id && to == &b.id)) else { continue };
			for fact in list.as_arr().unwrap_or(&[]) {
				if fact.get("kind").and_then(Value::as_str) == Some("clear") {
					continue;
				}
				let words = fact.get("text").and_then(Value::as_str).unwrap().to_string();
				let words = with_ids(&words, &base_ids);
				// the base's line: "frames 112-116: moves ..." and "frames 4-7 sitting ..." both lose "frames " for "f";
				// the kernel writes no colon after the frames
				let words = words.strip_prefix("frames ").or_else(|| words.strip_prefix("frame ")).map(|rest| format!("f{rest}")).unwrap_or(words);
				let words = match words.split_once(' ') {
					Some((frames, rest)) if frames.ends_with(':') => format!("{} {rest}", frames.trim_end_matches(':')),
					_ => words,
				};
				let line = format!("{} {words}", binding.name);
				base_lines += 1;
				if lines.contains(&line) {
					same_lines += 1;
					continue;
				}
				// not the same words: the kernel still tells a fact of this kind for this person over frames that meet
				// the base's (where a flat box and the page's rounded box part, a span may begin or end a sample apart)
				let span = |f: &Value| -> (f64, f64) {
					let l = f.get("frames").and_then(Value::as_arr).unwrap();
					(l[0].as_f64().unwrap(), l[1].as_f64().unwrap())
				};
				let (from, to) = span(fact);
				let kind = fact.get("kind").unwrap();
				let twin = facts.iter().find(|f| f.get("subject").and_then(Value::as_str) == Some(&binding.id) && f.get("kind") == Some(kind) && span(f).0 <= to && from <= span(f).1);
				let twin = twin.unwrap_or_else(|| panic!("{name}: the base tells `{line}`; the kernel tells no {} fact of {} in these frames", kind.to_json(), binding.name));
				other.push(format!("{name}: base `{line}` | kernel `{} f{}-{} {}`", binding.name, span(twin).0, span(twin).1, twin.get("text").and_then(Value::as_str).unwrap_or("")));
			}
		}
	}
	println!("own measurement: {} fixtures, every document equal to the fixture's; {told} facts told; person notes of the base's page: {same_lines} of {base_lines} are the same line, {} tell the same kind over frames that meet, in other numbers", FIXTURES.len(), other.len());
	for line in &other {
		println!("  {line}");
	}
}

#[test]
fn a_rig_character_is_carried_and_said_not_measured_in_every_answer() {
	if !built() {
		println!("own measurement: cc-measure is not built in this tree; the carried character's answer is not compared");
		return;
	}
	let mut k = Kernel::new();
	let path = format!("{}/../../fixtures/06-human-carried.cclayproject", env!("CARGO_MANIFEST_DIR"));
	result(&json::parse(&k.handle(&format!(r#"{{"method":"open","session":"s","params":{{"path":{}}}}}"#, Value::str(path).to_json()))).unwrap());
	let before = doc(&mut k);
	let rig = before.path(&["scenes", "scenes"]).and_then(Value::as_arr).unwrap()[0].path(&["stage", "characters"]).and_then(Value::as_arr).unwrap()[0].clone();
	let obs = eval(&mut k, "crate = box(0.5, 0.5, 0.5, at=(3, 3))\nzoe = person(sit, at=crate)");
	check_observation(&mut k, &obs);
	assert!(text(&obs).contains("not measured: character char-rig: "), "{}", text(&obs));
	let after = doc(&mut k);
	let rig_after = after.path(&["scenes", "scenes"]).and_then(Value::as_arr).unwrap()[0].path(&["stage", "characters"]).and_then(Value::as_arr).unwrap()[0].clone();
	assert_eq!(rig_after, rig, "the rig character's row is carried untouched, and no script name takes it");
}

#[test]
fn a_shot_s_picture_is_told_for_the_shots_an_eval_made_changed_or_framed_again() {
	if !built() {
		println!("own measurement: cc-measure is not built in this tree; what is told of a shot's picture is not compared");
		return;
	}
	let mut k = new_kernel();
	let first = eval(&mut k, "seat = box(0.45, 0.45, 0.45, at=(1, 1))\nana = person(stand, at=(0, -2)) | pin(40, (0, 0))\nplaced = shot(0, 100, subjects=[ana], eye=(0, 1.6, -6), look=(0, 1, 0), lens=35)\nframed = shot(100, 200, subjects=[ana], size=wide)");
	check_observation(&mut k, &first);
	// the record a name binds now (a shot whose line changes is made again under a new id)
	fn id(k: &mut Kernel, name: &str) -> String {
		Document::from_value(doc(k)).unwrap().kernel_block().names.iter().find(|b| b.name == name).unwrap().id.clone()
	}
	let of_picture = |obs: &Value, shot: &str| result(obs).get("facts").and_then(Value::as_arr).unwrap().iter().filter(|f| matches!(f.get("kind").and_then(Value::as_str), Some("size" | "view")) && f.get("subject").and_then(Value::as_str) == Some(shot)).count();
	let (placed, framed) = (id(&mut k, "placed"), id(&mut k, "framed"));
	assert!(of_picture(&first, &placed) > 0 && of_picture(&first, &framed) > 0, "an eval that makes a shot tells its picture: {}", text(&first));
	// the person moves: the framed shot is framed again (the same picture of the person is not told twice); the
	// placed shot's camera stays, its picture of the person is another now, and of it only what it newly cuts,
	// hides or has behind the camera is told
	let moved = eval(&mut k, "ana = person(stand, at=(3, -2)) | pin(40, (3, 0))");
	check_observation(&mut k, &moved);
	assert_eq!(result(&moved).path(&["changed", "reframed"]).unwrap().to_json(), r#"["framed"]"#);
	assert_eq!(of_picture(&moved, &placed), 0, "{}", text(&moved));
	let now = result(&call(&mut k, "measure", "{}")).get("facts").and_then(Value::as_arr).unwrap().to_vec();
	let before: Vec<String> = result(&first).get("facts").and_then(Value::as_arr).unwrap().iter().map(Value::to_json).collect();
	let changed_picture = now.iter().filter(|f| matches!(f.get("kind").and_then(Value::as_str), Some("size" | "view")) && f.get("subject").and_then(Value::as_str) == Some(placed.as_str())).any(|f| !before.contains(&f.to_json()));
	assert!(changed_picture, "the placed shot's picture did change with the person (else this test shows nothing)");
	// the framed shot's line written with another size: its picture is told again
	let closer = eval(&mut k, "framed = shot(100, 200, subjects=[ana], size=close)");
	check_observation(&mut k, &closer);
	let framed = id(&mut k, "framed");
	assert!(of_picture(&closer, &framed) > 0, "{}", text(&closer));
	assert_eq!(of_picture(&closer, &placed), 0, "{}", text(&closer));
	// asked for by name, a shot's whole picture is answered
	let asked = eval(&mut k, "facts(placed)");
	assert!(result(&asked).get("queries").and_then(Value::as_arr).unwrap().len() >= 1, "{}", text(&asked));
}

#[test]
fn a_shot_s_view_facts_of_set_pieces_it_is_not_about_are_left_out_and_counted() {
	if !built() {
		println!("own measurement: cc-measure is not built in this tree; what an answer leaves out is not compared");
		return;
	}
	let mut k = new_kernel();
	// a person in a doorway's sight line, a crate hiding her, a far piece the shot is not about
	let first = eval(&mut k, "wall = [box(2, 2.4, 0.15, at=(-1.5, 0)), box(2, 2.4, 0.15, at=(1.5, 0))]\nana = person(stand, at=(0, 3), face=180)\ncrate = box(1.2, 1.4, 0.4, at=(0, 2.2))\nfar = box(0.5, 0.5, 0.5, at=(-1.2, 5))\ns1 = shot(0, 24, subjects=[ana], eye=(0, 1.5, -3), look=(0, 1.2, 3), lens=35)");
	check_observation(&mut k, &first);
	assert!(result(&first).get("viewsLeftOut").is_none(), "a step that adds every thing leaves nothing out: {}", text(&first));
	let view_of = |obs: &Value, id: &str| result(obs).get("facts").and_then(Value::as_arr).unwrap().iter().any(|f| f.get("kind").and_then(Value::as_str) == Some("view") && (f.get("of").and_then(Value::as_str) == Some(id) || f.get("things").and_then(Value::as_arr).is_some_and(|t| t.iter().any(|x| x.as_str() == Some(id)))));
	let id = |k: &mut Kernel, name: &str| Document::from_value(doc(k)).unwrap().kernel_block().names.iter().find(|b| b.name == name).unwrap().id.clone();
	let (wall, crate_id, far, ana) = (id(&mut k, "wall"), id(&mut k, "crate"), id(&mut k, "far"), id(&mut k, "ana"));
	assert!(view_of(&first, &far), "{}", text(&first));
	// the shot again with another lens: the person, what hides her and the doorway are told; the far piece is counted
	let again = eval(&mut k, "s1 = shot(0, 24, subjects=[ana], eye=(0, 1.5, -3), look=(0, 1.2, 3), lens=50)");
	check_observation(&mut k, &again);
	for kept in [&ana, &crate_id, &wall] {
		assert!(view_of(&again, kept), "{kept} is told: {}", text(&again));
	}
	assert!(!view_of(&again, &far), "{}", text(&again));
	let s1 = id(&mut k, "s1");
	assert_eq!(result(&again).get("viewsLeftOut").unwrap().to_json(), format!(r#"[{{"shot":"{s1}","name":"s1","things":1}}]"#));
	assert!(text(&again).contains("view notes left out: s1 1 thing ("), "{}", text(&again));
	// inspect of the shot gives every view fact
	let all = result(&call(&mut k, "inspect", r#"{"name":"s1"}"#)).get("facts").and_then(Value::as_arr).unwrap().to_vec();
	assert!(all.iter().any(|f| f.get("of").and_then(Value::as_str) == Some(far.as_str()) || f.get("things").and_then(Value::as_arr).is_some_and(|t| t.iter().any(|x| x.as_str() == Some(far.as_str())))), "inspect gives the far piece");
	// a step that changes the piece and the shot tells it
	let moved = eval(&mut k, "far = box(0.5, 0.5, 0.5, at=(-1.4, 5))\ns1 = shot(0, 24, subjects=[ana], eye=(0, 1.5, -3), look=(0, 1.2, 3), lens=40)");
	check_observation(&mut k, &moved);
	let far = id(&mut k, "far");
	assert!(view_of(&moved, &far), "{}", text(&moved));
}

#[test]
fn the_left_out_line_names_an_inspect_for_every_shot_it_counts() {
	if !built() {
		println!("own measurement: cc-measure is not built in this tree; what an answer leaves out is not compared");
		return;
	}
	let mut k = new_kernel();
	let first = eval(&mut k, "ana = person(stand, at=(0, 3), face=180)\nfar = box(0.5, 0.5, 0.5, at=(-1.2, 5))\nnear = box(0.5, 0.5, 0.5, at=(1.2, 4))\ns1 = shot(0, 24, subjects=[ana], eye=(0, 1.5, -3), look=(0, 1.2, 3), lens=35)\ns2 = shot(24, 48, subjects=[ana], eye=(0.5, 1.5, -3), look=(0, 1.2, 3), lens=35)");
	check_observation(&mut k, &first);
	let again = eval(&mut k, "s1 = shot(0, 24, subjects=[ana], eye=(0, 1.5, -3), look=(0, 1.2, 3), lens=50)\ns2 = shot(24, 48, subjects=[ana], eye=(0.5, 1.5, -3), look=(0, 1.2, 3), lens=50)");
	check_observation(&mut k, &again);
	let rows = result(&again).get("viewsLeftOut").and_then(Value::as_arr).map(|a| a.len()).unwrap_or(0);
	assert_eq!(rows, 2, "{}", text(&again));
	assert!(text(&again).contains("; inspect(s1) and inspect(s2) give them all"), "{}", text(&again));
}
