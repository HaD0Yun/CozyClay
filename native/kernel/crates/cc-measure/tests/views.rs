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
