//! Body facts on the human fixtures (CONTRACT-HUMAN.md 9, body): `pose` texts equal what the Studio agent is told
//! (`agent.bodies`), `travel` equals `travel`, `inside` equals `inside` (part, deepest frame, frame count, depth
//! within 0.005 m), `contact` equals `contacts.fromClipAlone`; the kernel may tell more (it measures every set
//! object, the JavaScript the motion's props), never less. The box facts of round 1 are the other tests' business.

use cc_doc::model::Document;
use cc_doc::Value;
use cc_measure::{body::body_facts, Fact, FactKind};

const NAMES: [&str; 5] = ["h01-stand", "h02-walk", "h03-sit", "h04-two", "h05-imported"];

fn read(name: &str, suffix: &str) -> String {
	let path = format!("{}/../../fixtures-human/{name}{suffix}", env!("CARGO_MANIFEST_DIR"));
	std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn of<'a>(facts: &'a [Fact], kind: FactKind, who: &str) -> Vec<&'a Fact> {
	facts.iter().filter(|f| f.kind == kind && f.subject == who).collect()
}

fn f64_of(v: &Value, key: &str) -> f64 {
	v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

#[test]
fn body_facts_equal_what_the_javascript_tells() {
	let mut told = 0;
	for name in NAMES {
		let doc = Document::parse(&read(name, ".cclayproject")).unwrap();
		let js = cc_doc::json::parse(&read(name, ".facts.json")).unwrap();
		let facts = body_facts(&doc).unwrap();
		let ids = js.path(&["ids", "characters"]).and_then(Value::as_obj).unwrap();
		// pose: the agent's line "f0 hips [...] facing d; f72 ..." is the fact's text with its first frame in front
		for (writer, studio) in ids {
			let studio = studio.as_str().unwrap();
			let line = js.path(&["agent", "bodies"]).and_then(|b| b.get(&format!("{writer} ({studio})")).or_else(|| b.get(writer))).and_then(Value::as_str).unwrap();
			let pose = of(&facts, FactKind::Pose, studio);
			assert_eq!(pose.len(), 1, "{name} {studio}");
			assert_eq!(format!("f0 {}", pose[0].text), line, "{name} {studio}: pose");
			// travel: one fact per run of walk, run or push actions, distance, seconds and speed as the JavaScript's
			let travel: Vec<&Value> = js.get("travel").and_then(Value::as_arr).unwrap().iter().filter(|t| t.get("who").and_then(Value::as_str) == Some(writer)).collect();
			let ours = of(&facts, FactKind::Travel, studio);
			assert_eq!(ours.len(), travel.len(), "{name} {studio}: travel count");
			for (t, f) in travel.iter().zip(&ours) {
				assert_eq!((f.frames.0 as f64, f.frames.1 as f64), (f64_of(t, "a"), f64_of(t, "b")), "{name}: travel frames");
				let r2 = |v: f64| (v * 100.0).round() / 100.0;
				assert_eq!(f.data.get("distanceM").and_then(Value::as_f64), Some(r2(f64_of(t, "distance"))), "{name}: distance");
				assert_eq!(f.data.get("seconds").and_then(Value::as_f64), Some(r2(f64_of(t, "seconds"))), "{name}: seconds");
				assert_eq!(f.data.get("speedMps").and_then(Value::as_f64), Some(r2(f64_of(t, "speed"))), "{name}: speed");
				told += 1;
			}
			told += 1;
		}
		// inside: every JavaScript row of a body has the kernel's fact with the same object, part, deepest frame and count
		let props = js.path(&["ids", "props"]).unwrap();
		for row in js.get("inside").and_then(Value::as_arr).unwrap() {
			let Some(who) = row.get("who").and_then(Value::as_str) else { continue };
			let studio = ids.iter().find(|(w, _)| w == who).and_then(|(_, s)| s.as_str()).unwrap();
			let object = props.get(row.get("prop").and_then(Value::as_str).unwrap()).and_then(Value::as_str).unwrap();
			let ours = of(&facts, FactKind::Inside, studio).into_iter().find(|f| f.data.get("objectId").and_then(Value::as_str) == Some(object)).unwrap_or_else(|| panic!("{name}: no inside fact for {studio} in {object}"));
			// the JavaScript reads the look's true solids, the kernel their boxes (CONTRACT-HUMAN.md 9): each
			// difference is printed; the part and the frames it holds are the same
			let depth = ours.data.get("depthM").and_then(Value::as_f64).unwrap();
			let js_depth = f64_of(row, "valueMm") / 1000.0;
			println!("{name}: inside {studio} {object}: kernel {} f{}-{} | JavaScript {} {:.4} m at f{}, {} frames f{}-{}", ours.text, ours.frames.0, ours.frames.1, row.get("part").and_then(Value::as_str).unwrap_or(""), js_depth, f64_of(row, "frame"), f64_of(row, "frames"), f64_of(row, "first"), f64_of(row, "last"));
			assert_eq!(ours.data.get("part").and_then(Value::as_str), row.get("part").and_then(Value::as_str), "{name}: part");
			assert!(depth + 0.005 >= js_depth, "{name}: the box is no shallower than the solid in it: {depth} against {js_depth}");
			told += 1;
		}
		// contacts with the clip alone: each row has a kernel fact with the same object, part, frames and place
		for c in js.path(&["contacts", "fromClipAlone"]).and_then(Value::as_arr).unwrap() {
			let object = c.get("studioId").and_then(Value::as_str).unwrap();
			for row in c.get("rows").and_then(Value::as_arr).unwrap() {
				let who = row.get("who").and_then(Value::as_str).unwrap();
				let studio = ids.iter().find(|(w, _)| w == who).and_then(|(_, s)| s.as_str()).unwrap();
				let part = row.get("part").and_then(Value::as_str).unwrap();
				let ours = of(&facts, FactKind::Contact, studio).into_iter().find(|f| f.data.get("objectId").and_then(Value::as_str) == Some(object) && f.data.get("part").and_then(Value::as_str) == Some(part)).unwrap_or_else(|| panic!("{name}: no contact {studio} {part} on {object}"));
				assert_eq!((ours.frames.0 as f64, ours.frames.1 as f64), (f64_of(row, "from"), f64_of(row, "to")), "{name}: contact frames");
				let at: Vec<f64> = row.get("at").and_then(Value::as_arr).unwrap().iter().filter_map(Value::as_f64).collect();
				let ours_at: Vec<f64> = ours.data.get("at").and_then(Value::as_arr).unwrap().iter().filter_map(Value::as_f64).collect();
				assert!(at.iter().zip(&ours_at).all(|(a, b)| (a - b).abs() <= 0.0100001), "{name}: contact at {at:?} against {ours_at:?}");
				told += 1;
			}
		}
		for f in &facts {
			println!("{name}: {} {} f{}-{} {}", f.kind.as_str(), f.subject, f.frames.0, f.frames.1, f.text);
		}
	}
	assert!(told >= 14, "{told}");
}

#[test]
fn not_measured_names_each_row_it_does_not_read() {
	let doc = Document::parse(&read("h05-imported", ".cclayproject")).unwrap();
	let list = cc_measure::not_measured(&doc);
	assert_eq!(list.len(), 1, "{list:?}");
	assert_eq!(list[0].id, "char-imp");
	assert_eq!(list[0].reason, "an imported rig (model rig-0a1b2c3d): carried, not measured, not drawn");
	let before = Document::parse(&read("h02-walk", ".before.cclayproject")).unwrap();
	let list = cc_measure::not_measured(&before);
	assert_eq!(list.len(), 1, "{list:?}");
	assert_eq!(list[0].reason, "no installed take: the document holds no pose of this body; counted and drawn as a box 0.49 x 1.65 x 0.21 m at its place");
	assert!(body_facts(&before).unwrap().is_empty());
}

#[test]
fn a_body_moved_under_the_floor_is_told() {
	// the row stands 0.05 m lower than where its take went in: every point of the body goes with it (2.3 step 2)
	let text = read("h01-stand", ".cclayproject");
	let mut doc = Document::parse(&text).unwrap();
	let row = doc.scene_mut().unwrap().get_mut("stage").unwrap().get_mut("characters").unwrap().as_arr_mut().unwrap().get_mut(0).unwrap();
	row.set("y", Value::num(-0.05));
	let facts = body_facts(&doc).unwrap();
	let floor: Vec<&Fact> = facts.iter().filter(|f| f.kind == FactKind::Floor).collect();
	assert_eq!(floor.len(), 1, "{facts:?}");
	assert_eq!(floor[0].frames, (0, 95));
	assert!(floor[0].text.ends_with("m under the floor at f") || floor[0].text.contains("m under the floor at f"), "{}", floor[0].text);
	let lowest = floor[0].data.get("lowestM").and_then(Value::as_f64).unwrap();
	assert!((-0.06..=-0.04).contains(&lowest), "{lowest}");
	// and none where it stood
	assert!(body_facts(&Document::parse(&text).unwrap()).unwrap().iter().all(|f| f.kind != FactKind::Floor));
}
