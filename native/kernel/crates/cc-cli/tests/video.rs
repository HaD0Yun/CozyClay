//! The video commands end to end (CONTRACT-HUMAN.md 6.1): a human project written in the kernel's language (a set,
//! a person, the timeline, shots, a motion asked in words) and answered as the host answers it, with the takes the
//! base's own code compiled and installed for fixture h04-two (a second body and a block the install adds, the
//! block moved by a take). Then the frames of the whole timeline through the protocol and through the binary: how
//! many there are, the same bytes on any number of threads, and what a request without the new fields still does.
//!
//! The three frame counts are the ones the Studio's own export (export.shotVideo, scope timeline) recorded when it
//! opened these three documents: 216, 192 and 300.

use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_kernel::Kernel;

fn call(k: &mut Kernel, method: &str, params: Value) -> Value {
	let line = Value::obj(vec![("method", Value::str(method)), ("session", Value::str("s")), ("params", params)]).to_json();
	json::parse(&k.handle(&line)).unwrap()
}

fn result(v: &Value) -> &Value {
	assert_eq!(v.get("ok"), Some(&Value::Bool(true)), "{}", v.to_json());
	v.get("result").unwrap()
}

fn scratch(name: &str) -> String {
	let dir = std::env::temp_dir().join(format!("cc-cli-video-{}-{name}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	dir.to_string_lossy().into_owned()
}

/// A session "s" holding the turn: `head` is the timeline line, `shots` the shot lines.
fn turn(head: &str, shots: &[&str]) -> Kernel {
	let mut k = Kernel::new();
	result(&call(&mut k, "new", json::parse(r#"{"form":"human"}"#).unwrap()));
	let script = format!("{head}\ncrate = box(0.4, 0.4, 0.4, at=(1, 0, 0.9))\nana = person(at=(0, 0), face=90)\nm1 = motion(\"two people and a block\", frames=192)\n{}", shots.join("\n"));
	result(&call(&mut k, "eval", Value::obj(vec![("script", Value::str(script))])));
	let fixture = Document::parse(&std::fs::read_to_string(format!("{}/../../fixtures-human/h04-two.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
	let set = |fields: Vec<(&str, Value)>| Value::obj(fields);
	let ops = Value::Arr(vec![
		set(vec![("op", Value::str("set")), ("in", Value::str("characters")), ("id", Value::str("character-k1")), ("fields", Value::obj(vec![("motionTake", fixture.character_value("char-h1").unwrap().get("motionTake").unwrap().clone())]))]),
		set(vec![("op", Value::str("add")), ("in", Value::str("characters")), ("record", fixture.character_value("lowvis-b").unwrap().clone())]),
		set(vec![("op", Value::str("add")), ("in", Value::str("objects")), ("record", fixture.object_value("sculpt-2").unwrap().clone())]),
	]);
	let answer = call(&mut k, "fulfil", Value::obj(vec![("ask", Value::str("m1")), ("ops", ops), ("result", json::parse(r#"{"name":"run-1","installed":true,"report":"Made.","missing":"Missing: none"}"#).unwrap())]));
	assert!(result(&answer).get("text").and_then(Value::as_str).unwrap().starts_with("motion m1 installed: 192 frames on ana"), "{}", answer.to_json());
	k
}

fn frames(k: &mut Kernel, params: &str) -> Value {
	call(k, "frames", json::parse(params).unwrap())
}

fn files(v: &Value) -> Vec<String> {
	result(v).get("files").and_then(Value::as_arr).unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect()
}

fn bytes(files: &[String]) -> Vec<Vec<u8>> {
	files.iter().map(|f| std::fs::read(f).unwrap()).collect()
}

fn names(files: &[String]) -> Vec<String> {
	files.iter().map(|f| f.rsplit('/').next().unwrap().to_string()).collect()
}

const GAP: (&str, [&str; 2]) = ("timeline(264)", ["s1 = shot(0, 96, size=ws, subjects=[ana])", "s2 = shot(120, 216, eye=(4.2, 1.7, 4.4), look=(1, 0.9, 0.4))"]);

#[test]
fn the_whole_timeline_is_the_frames_the_studio_records() {
	for (label, head, shots, studio) in [("gap", GAP.0, &GAP.1[..], 216usize), ("whole", "timeline(192)", &["s1 = shot(0, 192, size=ws, subjects=[ana])"][..], 192), ("long", "timeline(300)", &["s1 = shot(0, 300, eye=(4.2, 1.7, 4.4), look=(1, 0.9, 0.4))"][..], 300)] {
		let mut k = turn(head, shots);
		let dir = scratch(label);
		let got = files(&frames(&mut k, &format!(r#"{{"view":"timeline","threads":0,"width":64,"height":36,"dir":"{dir}"}}"#)));
		assert_eq!(got.len(), studio, "{label}");
		assert_eq!(names(&got)[0], "frame-000000.png");
		assert_eq!(names(&got)[studio - 1], format!("frame-{:06}.png", studio - 1));
		let _ = std::fs::remove_dir_all(&dir);
	}
}

#[test]
fn any_number_of_threads_writes_the_same_frames() {
	let mut k = turn(GAP.0, &GAP.1);
	let one_dir = scratch("one");
	let one = files(&frames(&mut k, &format!(r#"{{"view":"timeline","width":96,"height":54,"dir":"{one_dir}"}}"#)));
	let want = bytes(&one);
	assert_eq!(want.len(), 216);
	for threads in [1u32, 2, 5, 0] {
		let dir = scratch(&format!("t{threads}"));
		let got = files(&frames(&mut k, &format!(r#"{{"view":"timeline","threads":{threads},"width":96,"height":54,"dir":"{dir}"}}"#)));
		assert_eq!(names(&got), names(&one), "{threads} threads");
		assert!(bytes(&got) == want, "{threads} threads");
		let _ = std::fs::remove_dir_all(&dir);
	}
	// a range of the timeline is those frames of it
	let part_dir = scratch("part");
	let part = files(&frames(&mut k, &format!(r#"{{"view":"timeline","threads":0,"from":90,"to":125,"width":96,"height":54,"dir":"{part_dir}"}}"#)));
	assert_eq!(names(&part), names(&one[90..=125]));
	assert!(bytes(&part) == want[90..=125]);
	// each file is the picture `render` answers for that frame: in a shot, between the shots, at the last frame
	for frame in [0usize, 48, 108, 168, 215] {
		let picture = call(&mut k, "render", json::parse(&format!(r#"{{"view":"timeline","frame":{frame},"width":96,"height":54}}"#)).unwrap());
		assert_eq!(result(&picture).get("png").and_then(Value::as_str).unwrap(), cc_kernel::base64::encode(&want[frame]), "f{frame}");
	}
	// between the shots the first shot's camera is held (it has one key, so `shot` holds the same camera there);
	// the bodies and the block move on
	let held = call(&mut k, "render", json::parse(r#"{"shot":"s1","frame":108,"width":96,"height":54}"#).unwrap());
	assert_eq!(result(&held).get("png").and_then(Value::as_str).unwrap(), cc_kernel::base64::encode(&want[108]));
	assert!(want[108] != want[95] && want[108] != want[119], "the scene moves under the held camera");
	for dir in [one_dir, part_dir] {
		let _ = std::fs::remove_dir_all(&dir);
	}
}

#[test]
fn a_request_without_the_new_fields_does_what_it_did() {
	let mut k = turn(GAP.0, &GAP.1);
	let dir = scratch("old");
	// no view: each frame through the shot that owns it, one by one; a frame no shot owns is an error that names it
	let refused = frames(&mut k, &format!(r#"{{"from":0,"to":215,"width":64,"height":36,"dir":"{dir}"}}"#));
	let error = refused.get("error").unwrap();
	assert_eq!(error.get("code").and_then(Value::as_str), Some("NOT_FOUND"), "{}", refused.to_json());
	assert!(error.get("message").and_then(Value::as_str).unwrap().contains("96"), "{}", refused.to_json());
	let owned = files(&frames(&mut k, &format!(r#"{{"from":0,"to":95,"width":64,"height":36,"dir":"{dir}"}}"#)));
	let timeline_dir = scratch("old-timeline");
	let timeline = files(&frames(&mut k, &format!(r#"{{"view":"timeline","from":0,"to":95,"width":64,"height":36,"dir":"{timeline_dir}"}}"#)));
	assert!(bytes(&owned) == bytes(&timeline), "inside a shot the timeline's frame is that shot's frame");
	// a range is still needed without the timeline view, and the thread count is a whole number from 0 to 256
	for (params, at) in [(format!(r#"{{"width":64,"height":36,"dir":"{dir}"}}"#), "from"), (format!(r#"{{"view":"plan","from":0,"width":64,"height":36,"dir":"{dir}"}}"#), "to"), (format!(r#"{{"view":"timeline","threads":257,"width":64,"height":36,"dir":"{dir}"}}"#), "threads"), (format!(r#"{{"view":"timeline","threads":1.5,"width":64,"height":36,"dir":"{dir}"}}"#), "threads")] {
		let answer = frames(&mut k, &params);
		let error = answer.get("error").unwrap_or_else(|| panic!("{params}: {}", answer.to_json()));
		assert_eq!(error.get("code").and_then(Value::as_str), Some("INVALID_ARGUMENT"), "{params}");
		assert!(error.to_json().contains(at), "{params}: {}", error.to_json());
	}
	for dir in [dir, timeline_dir] {
		let _ = std::fs::remove_dir_all(&dir);
	}
}

#[test]
fn the_binary_draws_a_project_file_s_timeline_on_every_core() {
	let mut k = turn(GAP.0, &GAP.1);
	let document = result(&call(&mut k, "doc", json::parse("{}").unwrap())).get("document").unwrap().to_json_pretty(2);
	let work = scratch("binary");
	std::fs::create_dir_all(&work).unwrap();
	let file = format!("{work}/project.cclayproject");
	std::fs::write(&file, format!("{document}\n")).unwrap();
	let run = |args: &[&str]| std::process::Command::new(env!("CARGO_BIN_EXE_cozykernel")).args(args).output().unwrap();
	let count = |dir: &str| std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0);
	let (all, one, old) = (format!("{work}/all"), format!("{work}/one"), format!("{work}/old"));
	let drawn = run(&["frames", &file, "--dir", &all, "--view", "timeline", "--threads", "0", "--width", "64", "--height", "36"]);
	assert!(drawn.status.success(), "{}", String::from_utf8_lossy(&drawn.stdout));
	assert_eq!(count(&all), 216);
	assert!(run(&["frames", &file, "--dir", &one, "--view", "timeline", "--width", "64", "--height", "36"]).status.success());
	for frame in [0, 100, 215] {
		let name = format!("frame-{frame:06}.png");
		assert!(std::fs::read(format!("{all}/{name}")).unwrap() == std::fs::read(format!("{one}/{name}")).unwrap(), "{name}");
	}
	// round 1's command line: a range, no view; a frame no shot owns ends it with exit code 1
	let refused = run(&["frames", &file, "--dir", &old, "--from", "0", "--to", "215", "--width", "64", "--height", "36"]);
	assert_eq!(refused.status.code(), Some(1));
	assert!(String::from_utf8_lossy(&refused.stdout).contains("NOT_FOUND"));
	// a file with no shot has no camera for its timeline, and the answer says what does draw it
	let bare = format!("{}/../../fixtures-human/h03-sit.cclayproject", env!("CARGO_MANIFEST_DIR"));
	let none = run(&["frames", &bare, "--dir", &old, "--view", "timeline", "--threads", "0", "--width", "64", "--height", "36"]);
	assert_eq!(none.status.code(), Some(1));
	assert!(String::from_utf8_lossy(&none.stdout).contains("the scene has no shot"), "{}", String::from_utf8_lossy(&none.stdout));
	assert!(run(&["frames", &bare, "--dir", &old, "--view", "plan", "--from", "0", "--to", "23", "--threads", "0", "--width", "64", "--height", "36"]).status.success());
	let _ = std::fs::remove_dir_all(&work);
}
