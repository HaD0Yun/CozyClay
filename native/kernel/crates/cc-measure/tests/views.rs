//! The `view` facts on scenes whose answer is known by hand.

use cc_doc::json::{self, Value};
use cc_doc::model::{Document, Form};
use cc_measure::{camera, shot, Set};

/// A box project with one person standing at the origin facing the camera, an optional wall, and one shot whose
/// camera stands at z = 5, 1 m up, looking along -z with a `fov` degree lens.
fn scene(wall: Option<(f64, f64)>, fov: f64, camera_x: f64) -> Document {
	let mut doc = Document::new_project(Form::Box);
	let person = json::parse(r#"{"id":"character-k1","model":"proxy-figure","posture":"stand","x":0,"y":0,"z":0,"rot":0,"scale":1,"tint":null,"hidden":false,"layer":{"waypoints":[]}}"#).unwrap();
	let mut objects = Vec::new();
	if let Some((x, width)) = wall {
		objects.push(json::parse(&format!(r##"{{"id":"sculpt-k1","name":"wall","renderer":"sculpt","x":{x},"y":0,"z":2,"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#c2c6c8","parent":null,"recipe":{{"version":1,"parts":[{{"id":"b1","shape":"box","size":[{width},3,0.1],"position":[0,1.5,0],"rotation":[0,0,0],"roundness":0.1}}]}}}}"##)).unwrap());
	}
	let shots = json::parse(&format!(r#"{{"version":8,"frameCount":48,"waypoints":[],"shots":[{{"id":"shot-k1","name":"s","startFrame":0,"endFrame":47,"subjectIds":["character-k1"],"cameraKeys":[{{"id":"camera-key-k1","frame":0,"framing":{{"pos":{{"x":{camera_x},"y":0.85,"z":5}},"yaw":0,"pitch":0,"fovDeg":{fov}}}}}],"camera":{{"mode":"keys"}}}}]}}"#)).unwrap();
	let s = doc.scene_mut().unwrap();
	s.set("objects", Value::Arr(objects));
	s.set("shotDocument", shots);
	s.get_mut("stage").unwrap().set("characters", Value::Arr(vec![person]));
	Document::parse(&doc.to_json()).unwrap()
}

fn view_of(doc: &Document, id: &str) -> Vec<(&'static str, Value)> {
	let set = Set::of(doc);
	let cam = camera::camera_at(doc, "shot-k1", 0.0).unwrap();
	shot::views_at(doc, &set, 0, &cam).into_iter().find(|(i, _, _)| i == id).unwrap().2
}
fn num(fields: &[(&'static str, Value)], key: &str) -> f64 {
	fields.iter().find(|(k, _)| *k == key).and_then(|(_, v)| v.as_f64()).unwrap()
}

#[test]
fn a_person_in_the_middle_of_a_wide_lens() {
	let doc = scene(None, 60.0, 0.0);
	let v = view_of(&doc, "character-k1");
	assert_eq!(num(&v, "share"), 1.0);
	// 1.7 m tall at 4.89 m (the near face) to 5.11 m: about 1.7 / (2 x 4.89 x tan 30) = 0.30 of the frame height
	let h = num(&v, "heightShare");
	assert!((h - 0.3).abs() <= 0.01, "{h}");
	assert_eq!(v.iter().find(|(k, _)| *k == "hiddenShare").unwrap().1, Value::num(0.0));
}

#[test]
fn a_tall_person_in_a_narrow_lens_is_cut_top_and_bottom() {
	let doc = scene(None, 10.0, 0.0);
	let v = view_of(&doc, "character-k1");
	let cut: Vec<&str> = v.iter().find(|(k, _)| *k == "cut").unwrap().1.as_arr().unwrap().iter().filter_map(Value::as_str).collect();
	assert_eq!(cut, ["top", "bottom"]);
	assert!(num(&v, "share") < 0.6);
}

#[test]
fn a_wall_over_the_left_half_hides_half() {
	// a wall at z = 2 from x = -3 to x = 0 covers the left half of the person's box as seen from x = 0
	let doc = scene(Some((-1.5, 3.0)), 60.0, 0.0);
	let v = view_of(&doc, "character-k1");
	let hidden = num(&v, "hiddenShare");
	assert!((hidden - 0.5).abs() <= 0.03, "{hidden}");
	let by = v.iter().find(|(k, _)| *k == "by").unwrap().1.as_arr().unwrap()[0].get("id").and_then(Value::as_str).unwrap().to_string();
	assert_eq!(by, "sculpt-k1");
	// and a person off to the side, out of the lens, is not in frame
	let doc = scene(None, 20.0, 6.0);
	let v = view_of(&doc, "character-k1");
	assert_eq!(v.iter().find(|(k, _)| *k == "inFrame").unwrap().1, Value::Bool(false));
}

// ---- the `view` facts of a whole shot: runs of sampled frames, and what is out of the frame listed together ----

fn view_facts(doc: &Document) -> Vec<cc_measure::Fact> {
	cc_measure::shot_facts(doc, &cc_measure::MeasureOptions::default()).unwrap().into_iter().filter(|f| f.kind == cc_measure::FactKind::View).collect()
}
fn pair(f: &cc_measure::Fact, key: &str) -> (f64, f64) {
	let l = f.data.get(key).and_then(Value::as_arr).unwrap();
	(l[0].as_f64().unwrap(), l[1].as_f64().unwrap())
}
fn edit(doc: &Document, change: impl FnOnce(&mut Value)) -> Document {
	let mut copy = Document::parse(&doc.to_json()).unwrap();
	change(copy.scene_mut().unwrap());
	Document::parse(&copy.to_json()).unwrap()
}

#[test]
fn a_still_shot_tells_each_thing_once_over_all_its_sampled_frames() {
	let doc = scene(Some((-1.5, 3.0)), 60.0, 0.0);
	let facts = view_facts(&doc);
	assert_eq!(facts.len(), 2, "{facts:#?}");
	let person = &facts[0];
	assert_eq!((person.subject.as_str(), person.frames), ("shot-k1", (0, 47)));
	assert_eq!(person.data.get("of").and_then(Value::as_str), Some("character-k1"));
	assert_eq!((pair(person, "share"), pair(person, "heightShare")), ((1.0, 1.0), (0.3, 0.3)));
	let hidden = pair(person, "hiddenShare");
	assert!(hidden.0 == hidden.1 && (hidden.0 - 0.5).abs() <= 0.03, "{hidden:?}");
	assert!(person.text.starts_with("character-k1: 100% in frame, 0.3 of the frame height; "), "{}", person.text);
	assert!(person.text.ends_with("of what faces the camera hidden (50% by sculpt-k1 \"wall\")") || (hidden.0 - 0.5).abs() > 0.005, "{}", person.text);
	// the wall's near face is 2.95 m from the lens, 3 m tall from the floor; the lens stands 0.85 m up and sees
	// 2.95 x tan 30 = 1.703 m up and down there: the wall shows up to y 2.553 of its 3 m (85%), is 3 / 3.406 = 0.88 of
	// the frame height, and is cut by the top edge only (x -3..0 is inside the 3.03 m half width)
	let wall = &facts[1];
	assert_eq!(wall.data.get("of").and_then(Value::as_str), Some("sculpt-k1"));
	assert_eq!(wall.text, "sculpt-k1 \"wall\": 85% in frame, 0.88 of the frame height; cut by the top edge");
	assert_eq!(wall.data.get("hiddenShare").map(|v| v.to_json()), Some("[0,0]".to_string()));
}

#[test]
fn what_is_out_of_the_frame_is_one_fact_that_lists_it() {
	// the lens looks past the person, and a named wall stands behind the camera
	let doc = edit(&scene(Some((6.0, 1.0)), 20.0, 6.0), |s| {
		s.get_mut("objects").unwrap().as_arr_mut().unwrap()[0].set("z", Value::num(9.0));
	});
	let facts = view_facts(&doc);
	let texts: Vec<&str> = facts.iter().map(|f| f.text.as_str()).collect();
	assert_eq!(texts, ["not in frame: character-k1", "behind the camera: sculpt-k1 \"wall\""]);
	assert!(facts.iter().all(|f| f.frames == (0, 47) && f.data.get("inFrame") == Some(&Value::Bool(false))));
	assert_eq!(facts[0].data.get("where").and_then(Value::as_str), Some("outside"));
	assert_eq!(facts[1].data.get("where").and_then(Value::as_str), Some("behind"));
	assert_eq!(facts[1].data.get("things").map(|v| v.to_json()), Some("[\"sculpt-k1\"]".to_string()));
}

#[test]
fn a_person_who_walks_out_of_the_frame_is_in_frame_and_then_listed_as_out() {
	// a 30 degree lens 5 m away shows 2.38 m to each side at 16:9; the person walks from x 0 to x 5 over the shot
	let doc = edit(&scene(None, 30.0, 0.0), |s| {
		let rows = s.get_mut("stage").unwrap().get_mut("characters").unwrap().as_arr_mut().unwrap();
		rows[0].set("layer", json::parse(r#"{"waypoints":[{"id":"waypoint-k1","frame":47,"x":5,"z":0,"heading":null}]}"#).unwrap());
	});
	let facts = view_facts(&doc);
	let (inside, outside): (Vec<_>, Vec<_>) = facts.iter().partition(|f| f.data.get("inFrame") == Some(&Value::Bool(true)));
	// sampled frames 0, 9, 19, 28, 38, 47: x 0, 0.96, 2.02, 2.98, 4.04, 5
	assert_eq!(inside.first().unwrap().frames.0, 0);
	assert!(inside.iter().all(|f| f.data.get("of").and_then(Value::as_str) == Some("character-k1")));
	assert!(inside.windows(2).all(|w| w[0].frames.1 < w[1].frames.0), "{inside:#?}");
	assert!(inside.last().unwrap().frames.1 <= 28);
	assert_eq!(outside.len(), 1, "{facts:#?}");
	assert_eq!((outside[0].text.as_str(), outside[0].frames.1), ("not in frame: character-k1", 47));
	assert!(outside[0].frames.0 > inside.last().unwrap().frames.1);
	// a run whose numbers change tells least and most
	let moving = inside.iter().find(|f| f.frames.0 != f.frames.1);
	if let Some(f) = moving {
		let (lo, hi) = pair(f, "heightShare");
		assert!(lo <= hi);
		assert_eq!(f.text.contains(" to "), pair(f, "share").0 != pair(f, "share").1 || lo != hi || pair(f, "hiddenShare").0 != pair(f, "hiddenShare").1, "{}", f.text);
	}
}

#[test]
fn a_box_the_camera_is_inside_shows_nothing_and_hides_nothing() {
	// the wall made 1 m thick and moved onto the camera (z 4.5 to 5.5 around the camera at z 5)
	let doc = edit(&scene(Some((0.0, 3.0)), 60.0, 0.0), |s| {
		let wall = &mut s.get_mut("objects").unwrap().as_arr_mut().unwrap()[0];
		wall.set("z", Value::num(5.0));
		wall.get_mut("recipe").unwrap().get_mut("parts").unwrap().as_arr_mut().unwrap()[0].set("size", json::parse("[3,3,1]").unwrap());
	});
	let facts = view_facts(&doc);
	assert_eq!(facts.len(), 2, "{facts:#?}");
	assert_eq!(facts[0].data.get("hiddenShare").map(|v| v.to_json()), Some("[0,0]".to_string()), "{}", facts[0].text);
	assert_eq!(facts[1].text, "the camera is inside: sculpt-k1 \"wall\"");
	assert_eq!(facts[1].data.get("where").and_then(Value::as_str), Some("around"));
}

#[test]
fn a_thing_a_script_named_is_written_by_that_name() {
	let doc = edit(&scene(Some((-1.5, 3.0)), 60.0, 0.0), |s| {
		let block = json::parse(r#"{"version":1,"counters":{},"names":[{"name":"ana","kind":"person","id":"character-k1","source":"","value":{}},{"name":"screen","kind":"thing","id":"sculpt-k1","source":"","value":{}}],"vars":[],"macros":[]}"#).unwrap();
		s.get_mut("stage").unwrap().set("kernel", block);
	});
	let facts = view_facts(&doc);
	assert!(facts[0].text.starts_with("ana: 100% in frame, ") && facts[0].text.ends_with("by screen)"), "{}", facts[0].text);
	assert!(facts[1].text.starts_with("screen: 85% in frame, "), "{}", facts[1].text);
}

/// Two poles 0.04 m wide and 8 m apart as one named thing, seen from 12 m; with `screen`, a wall in front of the
/// left pole only.
fn poles(screen: bool) -> Document {
	edit(&scene(None, 60.0, 0.0), |s| {
		let mut objects = vec![json::parse(r##"{"id":"sculpt-k1","name":"poles","renderer":"sculpt","x":0,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#c2c6c8","parent":null,"recipe":{"version":1,"parts":[{"id":"b1","shape":"box","size":[0.04,2,0.04],"position":[-4,1,0],"rotation":[0,0,0],"roundness":0.1},{"id":"b2","shape":"box","size":[0.04,2,0.04],"position":[4,1,0],"rotation":[0,0,0],"roundness":0.1}]}}"##).unwrap()];
		if screen {
			objects.push(json::parse(r##"{"id":"sculpt-k2","name":"screen","renderer":"sculpt","x":-4,"y":0,"z":2,"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#c2c6c8","parent":null,"recipe":{"version":1,"parts":[{"id":"b1","shape":"box","size":[2,3,0.1],"position":[0,1.5,0],"rotation":[0,0,0],"roundness":0.1}]}}"##).unwrap());
		}
		s.set("objects", Value::Arr(objects));
		let key = &mut s.get_mut("shotDocument").unwrap().get_mut("shots").unwrap().as_arr_mut().unwrap()[0].get_mut("cameraKeys").unwrap().as_arr_mut().unwrap()[0];
		key.get_mut("framing").unwrap().get_mut("pos").unwrap().set("z", Value::num(12.0));
	})
}

#[test]
fn a_thing_of_thin_parts_far_apart_is_seen_whole() {
	// each pole is 2 m tall at 12 m from a 60 degree lens (the frame is 13.86 m tall there): 0.14 of the frame height,
	// both inside the 12.3 m half width, nothing before them
	let doc = poles(false);
	let v = view_of(&doc, "sculpt-k1");
	assert_eq!((num(&v, "share"), num(&v, "heightShare")), (1.0, 0.14));
	assert_eq!(v.iter().find(|(k, _)| *k == "hiddenShare").unwrap().1, Value::num(0.0));
	// a wall before the left pole hides that pole: half of what the two equal poles show
	let doc = poles(true);
	let v = view_of(&doc, "sculpt-k1");
	assert_eq!(num(&v, "share"), 1.0);
	let hidden = num(&v, "hiddenShare");
	assert!((hidden - 0.5).abs() <= 0.02, "{hidden}");
	let by = v.iter().find(|(k, _)| *k == "by").unwrap().1.as_arr().unwrap()[0].get("id").and_then(Value::as_str).unwrap().to_string();
	assert_eq!(by, "sculpt-k2");
}

/// Every thing at every sampled frame of every shot is told by exactly one `view` fact, and that fact's least and
/// most hold the frame's own numbers and are reached at a frame of the run. Over the shared fixtures, and over a
/// corpus directory when CC_MEASURE_CORPUS names one (written by tools/corpus.mjs from the JS original before both were deleted, commit 6926e99).
#[test]
fn each_sampled_frame_of_each_thing_is_in_exactly_one_view_fact() {
	let mut files: Vec<String> = ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap", "06-human-carried", "07-empty"].iter().map(|n| format!("{}/../../fixtures/{n}.cclayproject", env!("CARGO_MANIFEST_DIR"))).collect();
	if let Ok(dir) = std::env::var("CC_MEASURE_CORPUS") {
		let mut more: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path().to_string_lossy().to_string()).filter(|n| n.ends_with(".cclayproject")).collect();
		more.sort();
		files.extend(more);
	}
	let (mut cells, mut facts_seen) = (0usize, 0usize);
	for file in &files {
		let doc = Document::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
		let set = Set::of(&doc);
		let all = view_facts(&doc);
		for s in doc.shots().iter().filter(|s| s.camera_mode == "keys" && !s.camera_keys.is_empty()) {
			let mine: Vec<&cc_measure::Fact> = all.iter().filter(|f| f.subject == s.id).collect();
			facts_seen += mine.len();
			// (fact index, share, height) of every frame an in-frame fact covers
			let mut reached: Vec<(usize, f64, f64)> = Vec::new();
			for frame in shot::sampled_frames(s, &[]) {
				let cam = camera::camera_at(&doc, &s.id, frame as f64).unwrap();
				for (id, _, fields) in shot::views_at(&doc, &set, frame, &cam) {
					cells += 1;
					let covering: Vec<usize> = mine
						.iter()
						.enumerate()
						.filter(|(_, f)| f.frames.0 <= frame && frame <= f.frames.1)
						.filter(|(_, f)| f.data.get("of").and_then(Value::as_str) == Some(&id) || f.data.get("things").and_then(Value::as_arr).map(|l| l.iter().any(|v| v.as_str() == Some(&id))).unwrap_or(false))
						.map(|(i, _)| i)
						.collect();
					assert_eq!(covering.len(), 1, "{file} {} f{frame} {id}: {covering:?}", s.id);
					let fact = mine[covering[0]];
					let told_in = fact.data.get("inFrame") == Some(&Value::Bool(true));
					assert_eq!(told_in, num(&fields, "share") > 0.0 || fields.iter().any(|(k, v)| *k == "inFrame" && *v == Value::Bool(true)), "{file} {} f{frame} {id}", s.id);
					if !told_in {
						continue;
					}
					let within = |key: &str, v: f64| {
						let (lo, hi) = pair(fact, key);
						lo <= v && v <= hi
					};
					assert!(within("share", num(&fields, "share")) && within("heightShare", num(&fields, "heightShare")), "{file} {} f{frame} {id}: {}", s.id, fact.text);
					assert_eq!(fact.data.get("cut"), fields.iter().find(|(k, _)| *k == "cut").map(|(_, v)| v), "{file} {} f{frame} {id}", s.id);
					if let Some(h) = fields.iter().find(|(k, _)| *k == "hiddenShare").and_then(|(_, v)| v.as_f64()) {
						assert!(within("hiddenShare", h), "{file} {} f{frame} {id}: hidden {h} in {}", s.id, fact.text);
					}
					for b in fields.iter().find(|(k, _)| *k == "by").unwrap().1.as_arr().unwrap() {
						let share = b.get("share").and_then(Value::as_f64).unwrap();
						if share == 0.0 {
							continue;
						}
						let told = fact.data.get("by").and_then(Value::as_arr).unwrap().iter().find(|t| t.get("id") == b.get("id")).unwrap_or_else(|| panic!("{file} {} f{frame} {id}: blocker {:?} not in {}", s.id, b.get("id"), fact.text));
						let l = told.get("share").and_then(Value::as_arr).unwrap();
						assert!(l[0].as_f64().unwrap() <= share && share <= l[1].as_f64().unwrap(), "{file} {} f{frame} {id}", s.id);
					}
					reached.push((covering[0], num(&fields, "share"), num(&fields, "heightShare")));
				}
			}
			for (i, fact) in mine.iter().enumerate().filter(|(_, f)| f.data.get("inFrame") == Some(&Value::Bool(true))) {
				let rows: Vec<&(usize, f64, f64)> = reached.iter().filter(|r| r.0 == i).collect();
				assert!(!rows.is_empty(), "{file} {}: a fact no frame holds: {}", s.id, fact.text);
				let least = |pick: fn(&(usize, f64, f64)) -> f64| rows.iter().map(|r| pick(r)).fold(f64::INFINITY, f64::min);
				let most = |pick: fn(&(usize, f64, f64)) -> f64| rows.iter().map(|r| pick(r)).fold(f64::NEG_INFINITY, f64::max);
				assert_eq!(pair(fact, "share"), (least(|r| r.1), most(|r| r.1)), "{file} {}: {}", s.id, fact.text);
				assert_eq!(pair(fact, "heightShare"), (least(|r| r.2), most(|r| r.2)), "{file} {}: {}", s.id, fact.text);
			}
		}
	}
	assert!(cells >= 150 && facts_seen >= 30, "{cells} {facts_seen}");
	println!("{} documents, {cells} things at sampled frames, {facts_seen} view facts", files.len());
}
