//! A human project through the JSON protocol (CONTRACT-HUMAN.md 3, 4, 7): the motion asked in words is told as
//! asked and never as made (rule 7); the host's answer (`fulfil`) installs the takes and the ask's state in one
//! transaction that one undo takes back; the next observation tells the bodies' facts through the measurement
//! (here a double that tells one fact per installed take, read from the document: the body lane builds the real
//! one); a journal brings asks and takes back; a box project does not know the new words.

#[path = "support/double.rs"]
mod double;

#[path = "support/calls.rs"]
mod calls;

use calls::*;
use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_doc::probe::SceneProbe;
use cc_doc::KernelResult;
use cc_kernel::{Kernel, Measure};
use cc_measure::{Fact, FactKind, MeasureOptions};

/// One `pose` fact per cast row with a take, its numbers read from the document's take, plus the double's own.
struct BodyDouble;

impl Measure for BodyDouble {
	fn facts(&self, doc: &Document, options: &MeasureOptions) -> KernelResult<Vec<Fact>> {
		let mut out = Vec::new();
		for c in doc.characters().into_iter().filter(|c| c.is_rig_model() && c.has_take) {
			let row = doc.character_value(&c.id).unwrap();
			let frames = row.path(&["motionTake", "spec", "frames"]).and_then(Value::as_f64).unwrap() as u32;
			out.push(Fact { kind: FactKind::Pose, subject: c.id.clone(), frames: (0, frames - 1), text: format!("take of {frames} frames at [{}, {}]", cc_doc::json::fmt_number(c.x), cc_doc::json::fmt_number(c.z)), data: Value::obj(vec![("frames", Value::num(frames as f64))]) });
		}
		out.extend(double::DoubleMeasure.facts(doc, options)?);
		Ok(out)
	}
}

/// A probe that knows a rig figure's body: with a take it stands 2 m along x of its row (a rule of this test
/// alone: the body lane reads the true body), without one at its row, as the double's standing box.
struct TakeProbe;

impl SceneProbe for TakeProbe {
	fn rest_height(&self, doc: &Document, posture: cc_doc::model::Posture, x: f64, z: f64, heading: f64, scale: f64) -> KernelResult<cc_doc::probe::Rest> {
		double::DoubleProbe.rest_height(doc, posture, x, z, heading, scale)
	}
	fn placement_at(&self, c: &cc_doc::model::CharacterRecord, frame: f64) -> KernelResult<cc_doc::probe::Placement> {
		double::DoubleProbe.placement_at(c, frame)
	}
	fn person_bounds(&self, c: &cc_doc::model::CharacterRecord, frame: f64) -> KernelResult<cc_doc::probe::Aabb> {
		double::DoubleProbe.person_bounds(c, frame)
	}
	fn figure_bounds(&self, _doc: &Document, c: &cc_doc::model::CharacterRecord, frame: f64) -> KernelResult<cc_doc::probe::Aabb> {
		let mut b = double::DoubleProbe.person_bounds(c, frame)?;
		if c.has_take {
			b.min[0] += 2.0;
			b.max[0] += 2.0;
		}
		Ok(b)
	}
}

/// The body double, with each shot's picture fact naming how many takes the scene holds: a picture that an
/// installed motion changes, as the real measurement's view of a body does.
struct Pictures;

impl Measure for Pictures {
	fn facts(&self, doc: &Document, options: &MeasureOptions) -> KernelResult<Vec<Fact>> {
		let takes = doc.characters().iter().filter(|c| c.has_take).count();
		let mut out = BodyDouble.facts(doc, options)?;
		for f in out.iter_mut().filter(|f| f.kind == FactKind::Size) {
			f.text = format!("{} over {takes} takes", f.text);
		}
		Ok(out)
	}
}

fn bodies_kernel() -> Kernel {
	let mut k = Kernel::new();
	k.set_measure_factory(|| (Box::new(Pictures) as Box<dyn Measure>, Box::new(TakeProbe) as Box<dyn SceneProbe>));
	result(&json::parse(&k.handle(r#"{"method":"new","session":"s","params":{"form":"human"}}"#)).unwrap());
	k
}

fn human_kernel() -> Kernel {
	let mut k = Kernel::new();
	k.set_measure_factory(|| (Box::new(BodyDouble) as Box<dyn Measure>, Box::new(double::DoubleProbe) as Box<dyn SceneProbe>));
	result(&json::parse(&k.handle(r#"{"method":"new","session":"s","params":{"form":"human"}}"#)).unwrap());
	k
}

/// The take of the fixture h01-stand (a figure standing, a hand raised and lowered; 96 frames), as a document saves it.
fn fixture_take() -> Value {
	let text = std::fs::read_to_string(format!("{}/../../fixtures-human/h01-stand.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap();
	let doc = Document::parse(&text).unwrap();
	doc.character_value("char-h1").unwrap().get("motionTake").unwrap().clone()
}

fn fulfil(k: &mut Kernel, params: Value) -> Value {
	call(k, "fulfil", &params.to_json())
}

fn installed(take: &Value, report: &str) -> Value {
	Value::obj(vec![
		("ask", Value::str("m1")),
		("ops", Value::Arr(vec![Value::obj(vec![("op", Value::str("set")), ("in", Value::str("characters")), ("id", Value::str("character-k1")), ("fields", Value::obj(vec![("motionTake", take.clone()), ("layer", Value::obj(vec![("waypoints", Value::Arr(vec![]))]))]))])])),
		("result", Value::obj(vec![("name", Value::str("run-1")), ("installed", Value::Bool(true)), ("report", Value::str(report)), ("missing", Value::str("Missing: none")), ("frames", Value::num(96.0)), ("characterIds", Value::Arr(vec![Value::str("character-k1")]))])),
	])
}

const SCENE: &str = "timeline(240)\ntable = part(box, size=(1.2, 0.75, 0.7), at=(0, 0, 1.6))\nana = person(at=(0, 0), face=0)\nm1 = motion(\"walks to the table and raises a hand\", who=[ana], frames=96)\ns1 = shot(0, 240, eye=(3, 1.6, 3), look=(0, 1, 0))";

#[test]
fn a_motion_is_asked_then_installed_in_one_transaction() {
	let mut k = human_kernel();
	let first = eval(&mut k, SCENE);
	check_observation(&mut k, &first);
	let t = text(&first);
	assert!(t.contains("asked: m1 (motion-k1) for ana, 96 frames: not made yet"), "{t}");
	assert!(t.contains("timeline: 240 frames (10 s)"), "{t}");
	assert_eq!(result(&first).get("form").and_then(Value::as_str), Some("human"));
	let asks = result(&first).get("asks").and_then(Value::as_arr).unwrap();
	assert_eq!(asks[0].to_json(), r#"{"id":"motion-k1","name":"m1","words":"walks to the table and raises a hand","who":[{"name":"ana","id":"character-k1"}],"frames":96}"#);
	// nothing an answer says before the host's answer claims a motion: no take, no fact of one
	// (the measurement may say of the body that it has no installed take: that is no claim of a motion)
	assert!(!t.lines().any(|l| l.contains(" installed: ") || l.contains("take of")), "{t}");
	let d = Document::from_value(doc(&mut k)).unwrap();
	assert_eq!(d.frame_count(), 240);
	let row = d.character_value("character-k1").unwrap();
	assert_eq!(row.get("model").and_then(Value::as_str), Some("x-bot-tpose"));
	assert!(row.get("motionTake").unwrap().is_null());
	let listed = result(&call(&mut k, "asks", r#"{"status":"asked"}"#)).get("asks").and_then(Value::as_arr).unwrap().to_vec();
	assert_eq!(listed.len(), 1);
	assert_eq!(listed[0].get("revision").and_then(Value::as_f64), Some(revision(&mut k)), "the ask carries the revision its eval made");
	// a later eval names what still waits
	let later = eval(&mut k, "s2 = shot(0, 1, eye=(0, 6, 0.1), look=(0, 0, 0))\ndel(s2)");
	check_observation(&mut k, &later);
	// the same ask again writes nothing
	let same = eval(&mut k, "m1 = motion(\"walks to the table and raises a hand\", who=[ana], frames=96)");
	check_observation(&mut k, &same);
	assert!(text(&same).contains("motion asks not made yet: m1 (motion-k1)"), "{}", text(&same));
	assert_eq!(result(&same).get("asks").and_then(Value::as_arr).unwrap().len(), 0);
	let script = result(&call(&mut k, "inspect", "{}")).get("script").and_then(Value::as_str).unwrap().to_string();
	assert!(script.starts_with("timeline(240)\n"), "{script}");
	assert!(script.contains("# motion-k1 asked, not made yet"), "{script}");

	// the host's answer: the take and the ask in one transaction
	let before = (doc(&mut k), revision(&mut k));
	let take = fixture_take();
	let answer = fulfil(&mut k, installed(&take, "Made: ana raises the right hand."));
	let r = result(&answer);
	let t = r.get("text").and_then(Value::as_str).unwrap();
	assert!(t.starts_with("motion m1 installed: 96 frames on ana | 1 thing (1 part), 1 person, 1 shot, 1 take"), "{t}");
	assert!(t.contains("ana f0-95 take of 96 frames at [0, 0]"), "the body's fact is told: {t}");
	assert!(t.contains("Made: ana raises the right hand.") && t.contains("Missing: none"), "{t}");
	assert_eq!(r.get("ask").and_then(|a| a.get("status")).and_then(Value::as_str), Some("installed"));
	assert_eq!(r.get("revision").and_then(Value::as_f64), Some(before.1 + 1.0));
	// every number of the head line is the document's
	let d = Document::from_value(doc(&mut k)).unwrap();
	assert_eq!(d.characters().iter().filter(|c| c.has_take).count(), 1);
	assert_eq!(d.character_value("character-k1").unwrap().path(&["motionTake", "spec", "frames"]).and_then(Value::as_f64), Some(96.0));
	let script = result(&call(&mut k, "inspect", "{}")).get("script").and_then(Value::as_str).unwrap().to_string();
	assert!(script.contains("# motion-k1 installed, 96 frames"), "{script}");
	assert!(!script.contains("edited outside the script"), "a take is not an edit of the script's line: {script}");
	// the next eval tells nothing again: the body's fact stands
	let next = eval(&mut k, "table = part(box, size=(1.2, 0.75, 0.7), at=(0, 0, 1.6))");
	check_observation(&mut k, &next);
	assert!(result(&next).get("standing").and_then(Value::as_f64).unwrap() >= 1.0);
	assert!(!text(&next).contains("motion asks not made yet"), "{}", text(&next));
	// an answered ask is not answered again
	let again = fulfil(&mut k, installed(&take, "x"));
	let (code, _, message) = error(&again);
	assert_eq!(code, "INVALID_ARGUMENT");
	assert!(message.contains("motion-k1 is installed already"), "{message}");
	// gap() with a rig figure reads its box at frame 0 through the measurement; its value is not known while the
	// script runs
	let gap = eval(&mut k, "gap(ana, table)");
	check_observation(&mut k, &gap);
	assert!(result(&gap).get("queries").and_then(Value::as_arr).unwrap().iter().any(|q| q.as_str().unwrap().starts_with("gap(ana, table) = 1.14 m")), "{}", text(&gap));
	// a person moved: its take goes with the row, and the answer says so
	let moved = eval(&mut k, "ana = person(at=(1, 0.5), face=30)");
	check_observation(&mut k, &moved);
	assert!(text(&moved).contains("ana: moved with its motion"), "{}", text(&moved));
	let d = Document::from_value(doc(&mut k)).unwrap();
	assert_eq!(d.character_value("character-k1").unwrap().get("motionTake"), Some(&take));
	// undo the move (the eval of the same table wrote nothing), then the whole motion (take and ask)
	result(&call(&mut k, "tx", r#"{"action":"undo"}"#));
	let undone = result(&call(&mut k, "tx", r#"{"action":"undo"}"#)).get("undone").and_then(Value::as_str).unwrap().to_string();
	assert_eq!(undone, "motion");
	assert_eq!(doc(&mut k), before.0, "one undo takes the motion back whole");
	// deleting the name removes the ask's entry; a take stays with its person
	result(&call(&mut k, "tx", r#"{"action":"redo"}"#));
	let gone = eval(&mut k, "del(m1)");
	check_observation(&mut k, &gone);
	let d = Document::from_value(doc(&mut k)).unwrap();
	assert!(cc_lang::human::asks_of(&d).unwrap().is_empty());
	assert!(d.characters()[0].has_take);
}

#[test]
fn a_motion_not_installed_is_said_so_and_writes_no_record() {
	let mut k = human_kernel();
	eval(&mut k, SCENE);
	let before = doc(&mut k);
	// ops with a motion not installed are refused, as is an install that sets no take
	let bad = fulfil(&mut k, Value::obj(vec![("ask", Value::str("motion-k1")), ("ops", json::parse(r#"[{"op":"timeline","frameCount":300}]"#).unwrap()), ("result", json::parse(r#"{"installed":false,"notInstalled":"x"}"#).unwrap())]));
	assert_eq!(error(&bad).0, "INVALID_ARGUMENT");
	let none = fulfil(&mut k, Value::obj(vec![("ask", Value::str("motion-k1")), ("ops", json::parse(r#"[{"op":"timeline","frameCount":300}]"#).unwrap()), ("result", json::parse(r#"{"installed":true}"#).unwrap())]));
	let (code, _, message) = error(&none);
	assert_eq!(code, "INVALID_ARGUMENT");
	assert!(message.contains("sets a take"), "{message}");
	assert_eq!(doc(&mut k), before, "a refused answer leaves the document");
	let answer = fulfil(&mut k, Value::obj(vec![("ask", Value::str("motion-k1")), ("result", json::parse(r#"{"installed":false,"notInstalled":"the writer stopped: no model answered","report":"Nothing was made."}"#).unwrap())]));
	let t = text(&answer);
	assert!(t.starts_with("motion m1 not installed: the writer stopped: no model answered | 1 thing (1 part), 1 person, 1 shot, 0 takes"), "{t}");
	assert!(t.contains("Nothing was made."), "{t}");
	let d = Document::from_value(doc(&mut k)).unwrap();
	assert!(!d.characters()[0].has_take);
	let script = result(&call(&mut k, "inspect", "{}")).get("script").and_then(Value::as_str).unwrap().to_string();
	assert!(script.contains("# motion-k1 not installed: the writer stopped: no model answered"), "{script}");
	// other words make another ask; an answered one stays as the record of what was asked
	let other = eval(&mut k, "m1 = motion(\"raises a hand\", who=[ana])");
	check_observation(&mut k, &other);
	assert!(text(&other).contains("asked: m1 (motion-k2) for ana: not made yet"), "{}", text(&other));
	let all = result(&call(&mut k, "asks", "{}")).get("asks").and_then(Value::as_arr).unwrap().to_vec();
	assert_eq!(all.iter().map(|a| a.get("status").and_then(Value::as_str).unwrap()).collect::<Vec<_>>(), vec!["notInstalled", "asked"]);
	// a pending ask asked again with other words is replaced
	let third = eval(&mut k, "m1 = motion(\"raises both hands\", who=[ana])");
	check_observation(&mut k, &third);
	let all = result(&call(&mut k, "asks", "{}")).get("asks").and_then(Value::as_arr).unwrap().to_vec();
	assert_eq!(all.iter().map(|a| a.get("id").and_then(Value::as_str).unwrap()).collect::<Vec<_>>(), vec!["motion-k1", "motion-k3"]);
}

#[test]
fn a_journal_brings_asks_and_takes_back() {
	let dir = std::env::temp_dir().join(format!("cc-kernel-human-journal-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	let dir = dir.to_str().unwrap().to_string();
	let mut k = Kernel::new();
	result(&json::parse(&k.handle(&format!(r#"{{"method":"new","session":"s","params":{{"form":"human","journal":"{dir}"}}}}"#))).unwrap());
	eval(&mut k, SCENE);
	fulfil(&mut k, installed(&fixture_take(), "Made."));
	let before = doc(&mut k);
	k.handle(r#"{"method":"close","session":"s"}"#);
	let mut again = Kernel::new();
	result(&json::parse(&again.handle(&format!(r#"{{"method":"open","session":"s","params":{{"journal":"{dir}"}}}}"#))).unwrap());
	assert_eq!(doc(&mut again), before);
	let asks = result(&call(&mut again, "asks", "{}")).get("asks").and_then(Value::as_arr).unwrap().to_vec();
	assert_eq!(asks[0].get("status").and_then(Value::as_str), Some("installed"));
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn prepare_names_the_recipes_the_host_makes_and_eval_writes_them() {
	let mut k = human_kernel();
	let script = "lamp = [part(cylinder, size=(0.3, 0.05, 0.3)), part(cylinder, size=(0.04, 1.4, 0.04), taper=0.2, at=(0, 0.05, 0))]\nana = person(at=(1, 0))";
	let p = result(&call(&mut k, "prepare", &Value::obj(vec![("script", Value::str(script))]).to_json())).clone();
	let recipes = p.get("recipes").and_then(Value::as_arr).unwrap();
	assert_eq!(recipes.len(), 1);
	assert_eq!(recipes[0].get("name").and_then(Value::as_str), Some("lamp"));
	assert_eq!(recipes[0].get("line").and_then(Value::as_f64), Some(1.0));
	assert_eq!(doc(&mut k), doc(&mut human_kernel()), "prepare writes nothing");
	// without the recipe: UNSUPPORTED at the line; with the Studio's refusal: SCRIPT with its sentence
	let unprepared = eval(&mut k, script);
	let (code, line, _) = error(&unprepared);
	assert_eq!((code, line), ("UNSUPPORTED", Some(1.0)));
	let refused = call(&mut k, "eval", &Value::obj(vec![("script", Value::str(script)), ("recipes", json::parse(r#"{"lamp":{"error":"Recipe refused at parts[b2].taper: must be from -1 to 1"}}"#).unwrap())]).to_json());
	let (code, line, message) = error(&refused);
	assert_eq!((code, line, message), ("SCRIPT", Some(1.0), "lamp: Recipe refused at parts[b2].taper: must be from -1 to 1"));
	// with the Studio's answer: the record holds it, and a part left out is said
	let recipe = recipes[0].get("recipe").unwrap().clone();
	let answer = Value::obj(vec![("lamp", Value::obj(vec![("recipe", recipe.clone()), ("footprint", json::parse(r#"{"width":0.3,"depth":0.3}"#).unwrap()), ("height", Value::num(1.45)), ("skipped", json::parse(r#"[{"id":"b3","error":"parts[b3]: an example"}]"#).unwrap())]))]);
	let obs = call(&mut k, "eval", &Value::obj(vec![("script", Value::str(script)), ("recipes", answer)]).to_json());
	check_observation(&mut k, &obs);
	assert!(text(&obs).contains("lamp: part b3 left out: parts[b3]: an example"), "{}", text(&obs));
	let d = Document::from_value(doc(&mut k)).unwrap();
	let row = d.object_value("sculpt-k1").unwrap();
	assert_eq!(row.get("recipe"), Some(&recipe));
	assert_eq!(row.get("height").and_then(Value::as_f64), Some(1.45));
}

#[test]
fn a_box_project_does_not_know_the_new_words() {
	let mut k = double::double_kernel();
	result(&json::parse(&k.handle(r#"{"method":"new","session":"s","params":{"form":"box"}}"#)).unwrap());
	for (script, says) in [
		("t = part(box, size=(1, 1, 1))", "part is no function here: the script's functions are box, group, person, pin, shot, key"),
		("timeline(240)", "timeline is no function here"),
		("m = motion(\"walks\")", "motion is no function here"),
	] {
		let answer = eval(&mut k, script);
		let (code, line, message) = error(&answer);
		assert_eq!((code, line), ("SCRIPT", Some(1.0)), "{script}");
		assert!(message.contains(says), "{script}: {message}");
	}
	// a box project's names part, timeline and motion are plain names, as on the base
	let ok = eval(&mut k, "part = 2\ntimeline = box(1, 1, 1)\nmotion = person(at=(0, 0))");
	check_observation(&mut k, &ok);
	let d = Document::from_value(doc(&mut k)).unwrap();
	assert!(d.kernel_block().counters.iter().all(|(c, _)| c != "motion"));
	assert!(d.scene().unwrap().path(&["stage", "kernel", "asks"]).is_none(), "a box project's kernel block is round 1's");
	let summary = result(&call(&mut k, "revision", "{}")).clone();
	assert!(summary.get("counts").unwrap().get("takes").is_none());
}

#[test]
fn a_shorter_timeline_from_a_page_fits_the_shots_and_keeps_the_pins() {
	let mut k = double::double_kernel();
	result(&json::parse(&k.handle(r#"{"method":"new","session":"s","params":{"form":"box"}}"#)).unwrap());
	eval(&mut k, "ana = person(at=(0, 0)) | pin(300, at=(1, 1))\ns1 = shot(0, 200, eye=(0, 1.6, 4), look=(0, 1, 0))\ns2 = shot(200, 360, eye=(0, 1.6, 5), look=(0, 1, 0)) | key(330, eye=(1, 1.6, 5))");
	let p = call(&mut k, "patch", r#"{"ops":[{"op":"timeline","frameCount":150}]}"#);
	result(&p);
	let d = Document::from_value(doc(&mut k)).unwrap();
	assert_eq!(d.frame_count(), 150);
	let shots = d.shots();
	// the Studio's fit: the shot that starts past the end starts on the last frame, the one before it is cut to end
	// before it, its keys move inside it
	assert_eq!(shots.iter().map(|s| (s.start_frame, s.end_frame)).collect::<Vec<_>>(), vec![(0.0, 148.0), (149.0, 149.0)]);
	assert_eq!(shots[1].camera_keys.len(), 1, "two keys on one frame: the later one stays");
	assert_eq!(shots[1].camera_keys[0].framing.pos[0], 1.0);
	assert_eq!(d.characters()[0].waypoints[0].frame, 300.0, "a pin past the end stays, as the Studio keeps it");
}

fn camera_x(k: &mut Kernel, shot: &str) -> f64 {
	let d = Document::from_value(doc(k)).unwrap();
	let id = d.kernel_block().names.into_iter().find(|n| n.name == shot).unwrap().id;
	d.shots().into_iter().find(|s| s.id == id).unwrap().camera_keys[0].framing.pos[0]
}

#[test]
fn an_installed_motion_frames_its_shots_again_and_tells_every_picture() {
	let mut k = bodies_kernel();
	// one script: the cast, the ask, a shot framed from a size word, a shot of another person, a fixed camera
	let first = eval(&mut k, "ana = person(at=(0, 0))\nbo = person(at=(4, 0))\nm1 = motion(\"walks\", who=[ana], frames=96)\ns1 = shot(0, 100, size=ws, subjects=[ana])\ns2 = shot(100, 200, size=ws, subjects=[bo])\ns3 = shot(200, 300, eye=(3, 1.6, 3), look=(0, 1, 0))");
	check_observation(&mut k, &first);
	let (x1, x2, x3) = (camera_x(&mut k, "s1"), camera_x(&mut k, "s2"), camera_x(&mut k, "s3"));
	let before = doc(&mut k);
	let take = fixture_take();
	let answer = fulfil(&mut k, installed(&take, "Made."));
	let r = result(&answer).clone();
	let t = r.get("text").and_then(Value::as_str).unwrap().to_string();
	// the shot framed from ana is framed on the body the take gives her (2 m along x); the others keep their camera
	assert_eq!(r.get("changed").unwrap().get("reframed").unwrap().to_json(), r#"["s1"]"#);
	assert!(t.lines().nth(1) == Some("reframed s1: framed again from its subjects where the installed motion puts them at its first frame"), "{t}");
	assert!((camera_x(&mut k, "s1") - x1 - 2.0).abs() < 1e-9, "s1 follows the body: {} from {x1}", camera_x(&mut k, "s1"));
	assert_eq!((camera_x(&mut k, "s2"), camera_x(&mut k, "s3")), (x2, x3));
	// an installed motion changes what every shot shows: each shot's picture is told, also the two not framed again
	for line in ["s1 f0-99 reads as 1 keys over 1 takes", "s2 f100-199 reads as 1 keys over 1 takes", "s3 f200-299 reads as 1 keys over 1 takes"] {
		assert!(t.lines().any(|l| l == line), "{line} in {t}");
	}
	// the ask records which rows it set a take on, with the take's id, from the document
	let ask = r.get("ask").unwrap();
	assert_eq!(ask.get("took").unwrap().to_json(), format!(r#"[{{"id":"character-k1","takeId":{}}}]"#, take.get("takeId").map(|v| v.to_json()).unwrap_or_else(|| "null".into())));
	// one undo takes the take, the ask's state and the reframed camera back
	result(&call(&mut k, "tx", r#"{"action":"undo"}"#));
	assert_eq!(doc(&mut k), before);
}

#[test]
fn a_later_motion_replaces_the_take_and_the_earlier_ask_says_so() {
	let mut k = human_kernel();
	eval(&mut k, SCENE);
	let take = fixture_take();
	fulfil(&mut k, installed(&take, "Made."));
	// another name asks another motion for the same person: its take replaces the first
	eval(&mut k, "m2 = motion(\"sits down\", who=[ana])");
	let mut second = take.clone();
	second.set("takeId", Value::str("take-motion-k2-character-k1"));
	if let Some(spec) = second.get_mut("spec") {
		spec.set("frames", Value::num(48.0));
	}
	let mut params = installed(&second, "Made.");
	params.set("ask", Value::str("m2"));
	let answer = fulfil(&mut k, params);
	assert!(text(&answer).starts_with("motion m2 installed: 48 frames on ana"), "{}", text(&answer));
	let script = result(&call(&mut k, "inspect", "{}")).get("script").and_then(Value::as_str).unwrap().to_string();
	assert!(script.contains("# motion-k1 installed, its take since replaced or removed"), "{script}");
	assert!(script.contains("# motion-k2 installed, 48 frames"), "{script}");
	// deleting the names: the first holds no take any more, the second's stays on its person, and each note says so
	let gone = eval(&mut k, "del(m1)\ndel(m2)");
	check_observation(&mut k, &gone);
	let t = text(&gone);
	assert!(t.contains("m1: its ask (motion-k1) is removed\n"), "{t}");
	assert!(t.contains("m2: its ask (motion-k2) is removed; the take it installed stays on ana"), "{t}");
	// an ask never answered: removed, nothing more to say
	eval(&mut k, "m3 = motion(\"waves\")");
	let t = text(&eval(&mut k, "del(m3)"));
	assert!(t.contains("m3: its ask (motion-k3) is removed") && !t.contains("stays on"), "{t}");
}

#[test]
fn an_ask_that_waits_names_the_people_as_they_are_in_the_scene() {
	let mut k = human_kernel();
	eval(&mut k, "ana = person(at=(0, 0))\nbo = person(at=(2, 0))\nm1 = motion(\"waves\", who=[ana])\nm2 = motion(\"nods\", who=[ana, bo])\nm3 = motion(\"all bow\")");
	let who = |k: &mut Kernel| -> Vec<String> { result(&call(k, "asks", "{}")).get("asks").and_then(Value::as_arr).unwrap().iter().map(|a| format!("{} {}", a.get("name").and_then(Value::as_str).unwrap(), a.get("who").unwrap().to_json())).collect() };
	// a person taken out: the ask that names only her goes with its name, the one that names another names him alone
	let gone = eval(&mut k, "del(ana)");
	check_observation(&mut k, &gone);
	let t = text(&gone);
	assert!(t.contains("m1: its ask (motion-k1) is removed: ana is not in the scene, and it names no one else"), "{t}");
	assert!(t.contains("m2: ana is not in the scene: its ask (motion-k2) now names bo"), "{t}");
	assert_eq!(who(&mut k), vec![r#"m2 ["character-k2"]"#, "m3 []"]);
	let script = result(&call(&mut k, "inspect", "{}")).get("script").and_then(Value::as_str).unwrap().to_string();
	assert!(!script.contains("m1 ="), "{script}");
	// declared again she has a new id, and the ask that names her holds it: a host is never handed a row that is gone
	let back = eval(&mut k, "ana = person(at=(1, 1))");
	check_observation(&mut k, &back);
	assert_eq!(who(&mut k), vec![r#"m2 ["character-k3","character-k2"]"#, "m3 []"]);
	let d = Document::from_value(doc(&mut k)).unwrap();
	for ask in cc_lang::human::asks_of(&d).unwrap() {
		for id in &ask.who {
			assert!(d.character_value(id).is_some(), "{} names {id}, a row of the cast", ask.id);
		}
	}
}

#[test]
fn a_person_moved_after_its_motion_says_what_goes_with_it() {
	let mut k = human_kernel();
	eval(&mut k, "crate = box(0.4, 0.4, 0.4, at=(1, 0, 0))\nana = person(at=(0, 0))\nm1 = motion(\"pushes the crate\", who=[ana])");
	// a take that moves the crate (an object track keyed by the crate's record id)
	let mut take = fixture_take();
	let mut raw = take.path(&["spec", "raw"]).unwrap().clone();
	raw.set("objects", Value::obj(vec![("sculpt-k1", Value::obj(vec![("vis", Value::str("AQ=="))]))]));
	let mut spec = take.get("spec").unwrap().clone();
	spec.set("raw", raw);
	take.set("spec", spec);
	fulfil(&mut k, installed(&take, "Made."));
	let moved = eval(&mut k, "ana = person(at=(2, 2))");
	check_observation(&mut k, &moved);
	assert!(text(&moved).contains("ana: moved with its motion; what its motion moves (crate) stays where the motion puts it"), "{}", text(&moved));
}

#[test]
fn the_same_request_again_asks_nothing_new_and_says_how_the_motion_stands() {
	let mut k = human_kernel();
	eval(&mut k, SCENE);
	// while it waits: the waiting line names it, and no second ask is written
	let waiting = eval(&mut k, SCENE);
	check_observation(&mut k, &waiting);
	assert!(text(&waiting).contains("motion asks not made yet: m1 (motion-k1)") && !text(&waiting).contains("asks nothing new"), "{}", text(&waiting));
	// not installed: the same script again does not ask again, and the answer says so with the host's reason
	fulfil(&mut k, Value::obj(vec![("ask", Value::str("m1")), ("result", json::parse(r#"{"installed":false,"notInstalled":"the writer stopped:\n no model answered"}"#).unwrap())]));
	let again = eval(&mut k, SCENE);
	check_observation(&mut k, &again);
	assert!(text(&again).lines().any(|l| l == "m1 (motion-k1): not installed: the writer stopped: no model answered; the same request again asks nothing new"), "{}", text(&again));
	assert_eq!(result(&call(&mut k, "asks", r#"{"status":"asked"}"#)).get("asks").and_then(Value::as_arr).unwrap().len(), 0);
	// other words ask again; installed, the same script again says the take that is there
	eval(&mut k, "m1 = motion(\"raises a hand\", who=[ana], frames=96)");
	let mut params = installed(&fixture_take(), "Made.");
	params.set("ask", Value::str("motion-k2"));
	fulfil(&mut k, params);
	let held = eval(&mut k, "m1 = motion(\"raises a hand\", who=[ana], frames=96)");
	check_observation(&mut k, &held);
	assert!(text(&held).lines().any(|l| l == "m1 (motion-k2): installed, 96 frames; the same request again asks nothing new"), "{}", text(&held));
}

// --- the motion tool's told fields (CONTRACT-HUMAN.md 13) ---

#[test]
fn a_motion_answer_tells_the_hosts_told_fields_line_by_line_after_the_report() {
	let mut k = human_kernel();
	eval(&mut k, SCENE);
	let mut params = installed(&fixture_take(), "Made: ana raises the right hand.");
	let told = json::parse(r#"{"clipSeconds":4,"used":"The motion uses these objects as boxes: table","contacts":["table (sculpt-1), where bodies meet it: ana right hand at [0.1, 0.75, 0] f40-60","floor (sculpt-2), where bodies meet it: ana left foot at [0, 0, 0] f0-20"],"bodies":[{"id":"character-k1","scale":1,"tint":null}],"facts":{"compile":2,"actions":{"ana (character-k1)":"0-95 walk, reach"},"rows":["rows: one","and 3 more"]},"two":"first\nsecond","empty":[],"none":null,"switched":[]}"#).unwrap();
	if let Value::Obj(fields) = &mut params {
		let result = fields.iter_mut().find(|(k, _)| k == "result").map(|(_, v)| v).unwrap();
		result.set("told", told);
	}
	let answer = fulfil(&mut k, params);
	let t = result(&answer).get("text").and_then(Value::as_str).unwrap().to_string();
	let lines: Vec<&str> = t.lines().collect();
	let at = lines.iter().position(|l| *l == "Made: ana raises the right hand.").expect(&t);
	let want = [
		"Missing: none",
		"clipSeconds: 4",
		"used: The motion uses these objects as boxes: table",
		"contacts: table (sculpt-1), where bodies meet it: ana right hand at [0.1, 0.75, 0] f40-60",
		"contacts: floor (sculpt-2), where bodies meet it: ana left foot at [0, 0, 0] f0-20",
		r#"bodies: {"id":"character-k1","scale":1,"tint":null}"#,
		"facts compile: 2",
		"facts actions ana (character-k1): 0-95 walk, reach",
		"facts rows: rows: one",
		"facts rows: and 3 more",
		"two: first",
		"two: second",
	];
	assert_eq!(&lines[at + 1..at + 1 + want.len()], &want[..], "{t}");
	// an empty list, an empty object and a null give no line
	assert!(!t.lines().any(|l| l.starts_with("empty") || l.starts_with("none") || l.starts_with("switched")), "{t}");
	// the answer's ask carries them (the host's step log reads them there)
	assert_eq!(result(&answer).get("ask").and_then(|a| a.path(&["result", "told", "clipSeconds"])).and_then(Value::as_f64), Some(4.0));
	// the told fields stay with the ask's result in the document
	let asks = result(&call(&mut k, "asks", "{}")).get("asks").and_then(Value::as_arr).unwrap().to_vec();
	assert_eq!(asks[0].path(&["result", "told", "facts", "compile"]).and_then(Value::as_f64), Some(2.0));
}
