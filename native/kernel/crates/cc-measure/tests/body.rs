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
		// pose: the agent's line "f0 hips [...] facing d; f72 ..." is the fact's text
		for (writer, studio) in ids {
			let studio = studio.as_str().unwrap();
			let line = js.path(&["agent", "bodies"]).and_then(|b| b.get(&format!("{writer} ({studio})")).or_else(|| b.get(writer))).and_then(Value::as_str).unwrap();
			let pose = of(&facts, FactKind::Pose, studio);
			assert_eq!(pose.len(), 1, "{name} {studio}");
			assert_eq!(pose[0].text, line, "{name} {studio}: pose");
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
			// both read the look's true solids (CONTRACT-HUMAN.md 12): each pair is printed; the part is the same and
			// the depth told (to 0.01 m) is within 0.005 m of the JavaScript's
			let depth = ours.data.get("depthM").and_then(Value::as_f64).unwrap();
			let js_depth = f64_of(row, "valueMm") / 1000.0;
			println!("{name}: inside {studio} {object}: kernel {} f{}-{} | JavaScript {} {:.4} m at f{}, {} frames f{}-{}", ours.text, ours.frames.0, ours.frames.1, row.get("part").and_then(Value::as_str).unwrap_or(""), js_depth, f64_of(row, "frame"), f64_of(row, "frames"), f64_of(row, "first"), f64_of(row, "last"));
			assert_eq!(ours.data.get("part").and_then(Value::as_str), row.get("part").and_then(Value::as_str), "{name}: part");
			assert!((depth - js_depth).abs() <= 0.0050001, "{name}: {depth} against {js_depth}");
			assert_eq!((ours.data.get("atFrame").and_then(Value::as_f64), ours.data.get("frameCount").and_then(Value::as_f64)), (Some(f64_of(row, "frame")), Some(f64_of(row, "frames"))), "{name}: deepest frame and frame count");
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
	assert_eq!(list[0].reason, "no take: the document holds no pose of this body; the kernel counts it as a box 0.49 x 1.65 x 0.21 m at its place");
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

/// A fixture with one keyed shot over its whole length: a camera at (x, y, z) looking along -z (yaw 0, pitch 0) with a
/// `fov` degree lens, framing `subjects`.
fn with_shot(name: &str, eye: [f64; 3], fov: f64, subjects: &[&str]) -> Document {
	let mut doc = Document::parse(&read(name, ".cclayproject")).unwrap();
	let frames = doc.frame_count();
	let ids = subjects.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(",");
	let shot = cc_doc::json::parse(&format!(r#"{{"id":"shot-k1","name":"s","startFrame":0,"endFrame":{},"subjectIds":[{ids}],"cameraKeys":[{{"id":"camera-key-k1","frame":0,"framing":{{"pos":{{"x":{},"y":{},"z":{}}},"yaw":0,"pitch":0,"fovDeg":{fov}}}}}],"camera":{{"mode":"keys"}}}}"#, frames - 1, eye[0], eye[1], eye[2])).unwrap();
	let shots = doc.scene_mut().unwrap().get_mut("shotDocument").unwrap().get_mut("shots").unwrap().as_arr_mut().unwrap();
	shots.push(shot);
	Document::parse(&doc.to_json()).unwrap()
}

/// The height share of a figure through a camera looking along -z from `eye`, worked out here from the corners of
/// its drawn parts alone (an independent projection: y over depth over tan(fov / 2)).
fn height_share(doc: &Document, id: &str, frame: u32, eye: [f64; 3], fov: f64) -> f64 {
	let bodies = cc_body::bodies(doc).unwrap();
	let body = bodies.iter().find(|b| b.id == id).unwrap();
	let tan = (fov.to_radians() / 2.0).tan();
	let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
	for p in cc_body::boxes_at(doc, body, frame).unwrap() {
		for c in cc_body::corners(&p) {
			let y = (c[1] - eye[1]) / (eye[2] - c[2]) / tan;
			lo = lo.min(y);
			hi = hi.max(y);
		}
	}
	(hi - lo) / 2.0
}

fn views<'a>(facts: &'a [Fact], of: &str) -> Vec<&'a Fact> {
	facts.iter().filter(|f| f.kind == FactKind::View && f.data.get("of").and_then(Value::as_str) == Some(of)).collect()
}

#[test]
fn a_shot_frames_the_rig_figures_and_tells_what_it_shows() {
	let (eye, fov) = ([0.8, 1.0, 6.0], 45.0);
	let doc = with_shot("h04-two", eye, fov, &["char-h1", "lowvis-b"]);
	let facts = cc_measure::facts(&doc, &cc_measure::MeasureOptions::default()).unwrap();
	let size: Vec<&Fact> = facts.iter().filter(|f| f.kind == FactKind::Size).collect();
	assert!(!size.is_empty(), "the figures are subjects: {facts:?}");
	for id in ["char-h1", "lowvis-b"] {
		let runs = views(&facts, id);
		assert!(!runs.is_empty(), "{id}: {facts:?}");
		for run in &runs {
			let share = run.data.get("share").and_then(Value::as_arr).unwrap();
			assert_eq!(share[1].as_f64(), Some(1.0), "{id}: all of it in frame: {}", run.text);
			// every height told is one of the heights at the sampled frames, worked out again from the parts' corners
			let told = run.data.get("heightShare").and_then(Value::as_arr).unwrap().iter().filter_map(Value::as_f64).collect::<Vec<_>>();
			let sampled: Vec<f64> = cc_measure::shot::sampled_frames(&doc.shots()[0], &[]).into_iter().filter(|f| *f >= run.frames.0 && *f <= run.frames.1).map(|f| (height_share(&doc, id, f, eye, fov) * 100.0).round() / 100.0).collect();
			let (lo, hi) = (sampled.iter().copied().fold(f64::INFINITY, f64::min), sampled.iter().copied().fold(f64::NEG_INFINITY, f64::max));
			assert_eq!(told, vec![lo, hi], "{id} f{}-{}: {}", run.frames.0, run.frames.1, run.text);
			println!("{id} f{}-{}: {} (heights again from the corners: {lo} to {hi})", run.frames.0, run.frames.1, run.text);
		}
	}
	// the anchor of the key is where the subjects' Hips are: the camera does not move with one key, so it is the key's
	let cam = cc_measure::camera_at(&doc, "shot-k1", 100.0).unwrap();
	assert_eq!(cam.position, eye);
}

#[test]
fn a_wall_between_the_camera_and_a_figure_hides_it() {
	// h03: the wall stands at z 2.4 (3 m wide, 2.2 m high); the camera behind it at z 6 sees the wall, not the body
	let (eye, fov) = ([0.0, 1.0, 6.0], 45.0);
	let doc = with_shot("h03-sit", eye, fov, &["char-h1"]);
	let facts = cc_measure::facts(&doc, &cc_measure::MeasureOptions::default()).unwrap();
	let hidden: Vec<&Fact> = facts.iter().filter(|f| f.kind == FactKind::Hidden).collect();
	assert!(!hidden.is_empty(), "{facts:?}");
	assert!(hidden.iter().all(|f| f.text.contains("occluded by sculpt-2 \"wall\"")), "{hidden:?}");
	for run in views(&facts, "char-h1") {
		let h = run.data.get("hiddenShare").and_then(Value::as_arr).unwrap();
		assert_eq!(h[0].as_f64(), Some(1.0), "{}", run.text);
		println!("{}", run.text);
	}
	// from in front of the wall nothing hides it
	let doc = with_shot("h03-sit", [0.0, 1.0, -4.0], 45.0, &["char-h1"]);
	let facts = cc_measure::facts(&doc, &cc_measure::MeasureOptions::default());
	// a camera at z -4 looking along -z looks away from the body: it is behind the camera
	let facts = facts.unwrap();
	assert!(views(&facts, "char-h1").is_empty());
	assert!(facts.iter().any(|f| f.kind == FactKind::Behind && f.text == "char-h1 behind camera"), "{facts:?}");
}

#[test]
fn a_figure_with_no_take_is_framed_as_its_box() {
	let (eye, fov) = ([0.0, 0.8, 5.0], 45.0);
	let mut doc = Document::parse(&read("h02-walk", ".before.cclayproject")).unwrap();
	let shot = cc_doc::json::parse(r#"{"id":"shot-k1","name":"s","startFrame":0,"endFrame":47,"subjectIds":["char-h1"],"cameraKeys":[{"id":"camera-key-k1","frame":0,"framing":{"pos":{"x":0,"y":0.8,"z":5},"yaw":0,"pitch":0,"fovDeg":45}}],"camera":{"mode":"keys"}}"#).unwrap();
	doc.scene_mut().unwrap().get_mut("shotDocument").unwrap().get_mut("shots").unwrap().as_arr_mut().unwrap().push(shot);
	let doc = Document::parse(&doc.to_json()).unwrap();
	let facts = cc_measure::facts(&doc, &cc_measure::MeasureOptions::default()).unwrap();
	let run = views(&facts, "char-h1");
	assert_eq!(run.len(), 1, "{facts:?}");
	let told = run[0].data.get("heightShare").and_then(Value::as_arr).unwrap()[0].as_f64().unwrap();
	assert_eq!(told, (height_share(&doc, "char-h1", 0, eye, fov) * 100.0).round() / 100.0, "{}", run[0].text);
	assert!(facts.iter().any(|f| f.kind == FactKind::NotMeasured && f.text.starts_with("no take: ")));
}

#[test]
fn the_probe_frames_a_rig_figure_by_its_drawn_parts() {
	use cc_doc::probe::SceneProbe;
	let doc = Document::parse(&read("h04-two", ".cclayproject")).unwrap();
	let cast = doc.characters();
	let probe = cc_measure::Probe;
	let b = probe.figure_bounds(&doc, &cast[1], 0.0).unwrap();
	// lowvis-b stands 0.9 of the cube look's body: about 1.49 m to the top of its head
	assert!((b.max[1] - b.min[1] - 1.49).abs() < 0.03, "{b:?}");
	assert_eq!(probe.person_bounds(&cast[1], 0.0).unwrap_err().code, cc_doc::ErrorCode::Unsupported);
}

#[test]
fn a_shape_that_is_not_a_plain_box_is_read_by_its_bounding_box_and_says_so() {
	// h02's post made a cylinder of the same standing box: the body walks through it as before
	let mut doc = Document::parse(&read("h02-walk", ".cclayproject")).unwrap();
	let post = doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap().get_mut(0).unwrap();
	let part = post.get_mut("recipe").unwrap().get_mut("parts").unwrap().as_arr_mut().unwrap().get_mut(0).unwrap();
	part.set("shape", Value::str("cylinder"));
	part.set("segments", Value::num(24.0));
	let doc = Document::parse(&doc.to_json()).unwrap();
	let facts = body_facts(&doc).unwrap();
	let inside: Vec<&Fact> = facts.iter().filter(|f| f.kind == FactKind::Inside).collect();
	assert_eq!(inside.len(), 1, "{facts:?}");
	assert!(inside[0].text.contains("inside sculpt \"post\" (its bounding box) at f"), "{}", inside[0].text);
	assert!(facts.iter().filter(|f| f.kind == FactKind::Contact).all(|f| f.text.contains("(its bounding box)")));
	let list = cc_measure::not_measured(&doc);
	assert!(list.iter().any(|u| u.id == "sculpt" && u.reason == "the kernel measures it as its bounding box 0.2 x 1.2 x 0.2 m (its parts are not plain boxes); the plan draws that box; shot pictures, sheets and videos (cozykernel, on the GPU) draw its parts"), "{list:?}");
	// a box project keeps round 1: such an object is carried and not measured
	assert!(cc_measure::Set::of(&doc).bounded == vec!["sculpt".to_string()]);
}

fn rows_mut(doc: &mut Document) -> &mut Vec<Value> {
	doc.scene_mut().unwrap().get_mut("stage").unwrap().get_mut("characters").unwrap().as_arr_mut().unwrap()
}

#[test]
fn a_hidden_rig_figure_gives_no_fact_and_is_not_listed_as_a_box() {
	for name in ["h02-walk", "h02-walk.before"] {
		let mut doc = Document::parse(&read(name, ".cclayproject")).unwrap();
		rows_mut(&mut doc)[0].set("hidden", Value::Bool(true));
		let doc = Document::parse(&doc.to_json()).unwrap();
		assert!(body_facts(&doc).unwrap().is_empty(), "{name}");
		let list = cc_measure::not_measured(&doc);
		assert!(list.iter().all(|u| u.what != "character"), "{name}: a hidden figure is neither counted nor drawn, and nothing says it is: {list:?}");
	}
}

#[test]
fn a_body_in_another_body_is_told_by_the_name_the_script_gave_it() {
	// h04: the second body's row is put where the first stands, so their drawn parts overlap from frame 0
	let mut doc = Document::parse(&read("h04-two", ".cclayproject")).unwrap();
	let first = [0.0, 0.0];
	{
		let rows = rows_mut(&mut doc);
		rows[1].set("x", Value::num(first[0] + 0.1));
		rows[1].set("z", Value::num(first[1]));
		// the take goes with its row (2.3 step 2): the placement is where the row stood
	}
	let plain = Document::parse(&doc.to_json()).unwrap();
	let inside = |doc: &Document| -> Vec<Fact> { body_facts(doc).unwrap().into_iter().filter(|f| f.kind == FactKind::Inside && f.data.get("objectId").and_then(Value::as_str) == Some("lowvis-b")).collect() };
	let told = inside(&plain);
	assert_eq!(told.len(), 1, "one fact for the pair, told for the earlier body: {told:?}");
	assert_eq!(told[0].subject, "char-h1");
	assert!(told[0].text.contains(" m inside lowvis-b (the boxes round both bodies' drawn parts) at f"), "{}", told[0].text);
	// the depth told is no deeper than the two bodies' boxes can overlap: under the larger body's width
	let depth = told[0].data.get("depthM").and_then(Value::as_f64).unwrap();
	assert!(depth > 0.02 && depth < 0.6, "{depth}");
	// with a script name bound to the row, the fact names the body by it
	let block = cc_doc::json::parse(r#"{"version":1,"counters":{},"names":[{"name":"bo","kind":"person","id":"lowvis-b","source":"bo = person()","value":{"kind":"person"}}],"vars":[],"macros":[]}"#).unwrap();
	doc.scene_mut().unwrap().get_mut("stage").unwrap().set(cc_doc::model::KERNEL_BLOCK_KEY, block);
	let named = Document::parse(&doc.to_json()).unwrap();
	let told = inside(&named);
	assert_eq!(told.len(), 1);
	assert!(told[0].text.contains(" m inside bo (the boxes round both bodies' drawn parts) at f"), "{}", told[0].text);
	println!("{}", told[0].text);
}

#[test]
fn a_camera_between_two_keys_is_anchored_on_the_subject_s_hips() {
	// h02 walks. Two keys, each the same offset from where the Hips are at its frame: between them the camera is
	// that offset from the middle of the two anchors (src/camera-move.js interpolateFraming at the ease's half way)
	let mut doc = Document::parse(&read("h02-walk", ".cclayproject")).unwrap();
	let bodies = cc_body::bodies(&doc).unwrap();
	let (a, b) = (0u32, 96u32);
	assert!(doc.frame_count() > b);
	let (ha, hb) = (cc_body::hips_at(&bodies[0], a).unwrap(), cc_body::hips_at(&bodies[0], b).unwrap());
	assert!(((ha[0] - hb[0]).powi(2) + (ha[2] - hb[2]).powi(2)).sqrt() > 0.5, "the body travels between the keys: {ha:?} {hb:?}");
	let offset = [1.25, 3.5];
	let key = |id: &str, frame: u32, h: [f64; 3]| format!(r#"{{"id":"{id}","frame":{frame},"framing":{{"pos":{{"x":{},"y":1.4,"z":{}}},"yaw":0.3,"pitch":-0.1,"fovDeg":40}}}}"#, h[0] + offset[0], h[2] + offset[1]);
	let shot = cc_doc::json::parse(&format!(r#"{{"id":"shot-k1","name":"s","startFrame":0,"endFrame":{b},"subjectIds":["char-h1"],"cameraKeys":[{},{}],"camera":{{"mode":"keys"}}}}"#, key("camera-key-k1", a, ha), key("camera-key-k2", b, hb))).unwrap();
	doc.scene_mut().unwrap().get_mut("shotDocument").unwrap().get_mut("shots").unwrap().as_arr_mut().unwrap().push(shot);
	let doc = Document::parse(&doc.to_json()).unwrap();
	let cam = cc_measure::camera_at(&doc, "shot-k1", ((a + b) / 2) as f64).unwrap();
	let want = [(ha[0] + hb[0]) / 2.0 + offset[0], (ha[2] + hb[2]) / 2.0 + offset[1]];
	assert!((cam.position[0] - want[0]).abs() < 1e-9 && (cam.position[2] - want[1]).abs() < 1e-9, "{:?} against {want:?}", cam.position);
	// at a key the camera is the key
	let at_a = cc_measure::camera_at(&doc, "shot-k1", a as f64).unwrap();
	assert!((at_a.position[0] - (ha[0] + offset[0])).abs() < 1e-12);
	// the row's own spot is not the anchor once the body has walked away from it
	let row = &doc.characters()[0];
	assert!((want[0] - offset[0] - row.x).abs() > 0.1 || (want[1] - offset[1] - row.z).abs() > 0.1);
}

#[test]
fn of_one_body_on_one_object_the_longest_contacts_are_told_and_the_rest_counted() {
	// h02's body walks its whole way over a slab whose top is the floor: every step is a contact of a foot
	let mut doc = Document::parse(&read("h02-walk", ".cclayproject")).unwrap();
	{
		let objects = doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap();
		let mut slab = objects[0].clone();
		slab.set("id", Value::str("sculpt-slab"));
		slab.set("name", Value::str("ground"));
		for (key, v) in [("x", 0.0), ("y", -0.2), ("z", 1.5), ("rot", 0.0), ("height", 0.2)] {
			slab.set(key, Value::num(v));
		}
		slab.set("footprint", cc_doc::json::parse(r#"{"width":10,"depth":10}"#).unwrap());
		let part = slab.get_mut("recipe").unwrap().get_mut("parts").unwrap().as_arr_mut().unwrap().get_mut(0).unwrap();
		part.set("size", cc_doc::json::parse("[10,0.2,10]").unwrap());
		part.set("position", cc_doc::json::parse("[0,0.1,0]").unwrap());
		objects.push(slab);
	}
	let doc = Document::parse(&doc.to_json()).unwrap();
	let facts = body_facts(&doc).unwrap();
	let on_slab: Vec<&Fact> = facts.iter().filter(|f| f.kind == FactKind::Contact && f.data.get("objectId").and_then(Value::as_str) == Some("sculpt-slab")).collect();
	let (own, rest): (Vec<&Fact>, Vec<&Fact>) = on_slab.iter().partition(|f| f.data.get("more").is_none());
	assert_eq!((own.len(), rest.len()), (cc_measure::body::CONTACT_ROWS, 1), "{on_slab:?}");
	// 13 contacts of the feet on the slab over the walk: 6 told, 7 counted
	assert_eq!(rest[0].data.get("more").and_then(Value::as_f64), Some(7.0), "{}", rest[0].text);
	let longest = rest[0].data.get("longestFrames").and_then(Value::as_f64).unwrap();
	assert!(own.iter().all(|f| f.data.get("frameCount").and_then(Value::as_f64).unwrap() >= longest), "the told ones are the longest");
	assert_eq!(rest[0].text, format!("meets sculpt-slab \"ground\" at 7 more places, each for {longest} frames or fewer"));
	for f in &own {
		// the slab stands 0.2 m high with its top on the floor: a sole on it is 0.2 m up in the slab's own frame
		let at: Vec<f64> = f.data.get("at").and_then(Value::as_arr).unwrap().iter().filter_map(Value::as_f64).collect();
		assert!((at[1] - 0.2).abs() <= 0.02, "{}", f.text);
		assert!(f.text.ends_with(" of its own frame") && f.text.contains(" foot meets sculpt-slab \"ground\" at ["), "{}", f.text);
	}
	// the post is met on fewer places: each is told, none counted
	assert!(facts.iter().filter(|f| f.kind == FactKind::Contact && f.data.get("objectId").and_then(Value::as_str) == Some("sculpt")).all(|f| f.data.get("more").is_none()));
}
