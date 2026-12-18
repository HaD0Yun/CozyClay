//! Export and the Studio sheet renderer retain the same project across frames.
//! A seek, another open project or a failed sample must not pin the previous camera.
use cc_doc::json::{parse, Value};
use cc_viewport::export::export_list;
use cc_viewport::picture::{Picture, PictureSource, Refused, View};

fn project(x: f64) -> Value {
	let template = r#"{"scenes":{"activeSceneId":"a","scenes":[{"id":"a",
		"stage":{"characters":[]},"objects":[],"shotDocument":{"frameCount":24,"shots":[
			{"id":"first","startFrame":0,"endFrame":9,"cameraKeys":[
				{"frame":0,"framing":{"pos":{"x":$start,"y":1,"z":3},"yaw":0,"pitch":0,"fovDeg":46}},
				{"frame":9,"framing":{"pos":{"x":5,"y":1,"z":3},"yaw":0,"pitch":0,"fovDeg":46}}]},
			{"id":"second","startFrame":14,"endFrame":23,"cameraKeys":[
				{"frame":14,"framing":{"pos":{"x":-2,"y":2,"z":2},"yaw":0,"pitch":0,"fovDeg":60}}]}
		]}}]}}"#;
	parse(&template.replace("$start", &x.to_string())).unwrap()
}

fn picture(frame: u32, view: View) -> Picture {
	Picture { frame, view, width: 640, height: 360, toon: true }
}

#[test]
fn prepared_and_single_frames_agree_across_cuts_and_gaps() {
	cc_viewport::list::bind();
	let doc = project(1.0);
	let other = project(4.0);
	let a = PictureSource::new(&doc);
	let b = PictureSource::new(&other);
	let first = picture(0, View::Timeline);
	let original = a.export(&first).unwrap().0.camera.world;
	assert_ne!(original, b.export(&first).unwrap().0.camera.world);
	assert_ne!(original, a.export(&picture(8, View::Timeline)).unwrap().0.camera.world);
	assert!(matches!(a.export(&picture(11, View::Shot(None))), Err(Refused::NotFound(_))));
	assert!(matches!(a.export(&picture(0, View::Shot(Some("gone".into())))), Err(Refused::NotFound(_))));
	for frame in [7, 23, 1, 11, 14, 0] {
		let p = picture(frame, View::Timeline);
		let (held, report, letters) = a.export(&p).unwrap();
		let (fresh, expected, count) = export_list(&doc, &p).unwrap();
		assert_eq!(held.camera.world, fresh.camera.world);
		assert_eq!(held.items.len(), fresh.items.len());
		assert_eq!(report.to_value(), expected.to_value());
		assert_eq!(letters, count);
	}
	assert_eq!(a.export(&first).unwrap().0.camera.world, original);
}

#[test]
fn a_missing_active_scene_is_still_an_error() {
	let doc = Value::Null;
	let source = PictureSource::new(&doc);
	for frame in [0, 1] {
		assert!(matches!(source.export(&picture(frame, View::Timeline)), Err(Refused::Invalid(_))));
	}
}
