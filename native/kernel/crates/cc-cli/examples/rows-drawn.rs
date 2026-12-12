//! Whether each `notMeasured` row's word on drawing holds for the pictures the kernel draws: for each project file,
//! the rows `cc_measure::not_measured` gives and, for each object and character row, whether the whole timeline's
//! picture (the draw list `cozykernel video` draws, cc_viewport::picture) holds a visible item of that record on a
//! layer the shot camera draws, at any of the sampled frames. No GPU: the list only. Lane lang-effect's measure.
//!
//!   cargo run -j 2 --release -p cc-cli --example rows-drawn -- <project file>...
//!
//! Prints one JSON line per row: { file, what, id, reason, drawnFrames, litFrames (a light object lights the picture),
//! shotDrawable (a picture through a shot row's camera is made), sampled }.
use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_viewport::picture::{export_camera, view_doc, View, SHOT_CAMERA_LAYERS};

fn main() {
	for file in std::env::args().skip(1) {
		let root = json::parse(&std::fs::read_to_string(&file).expect("a readable file")).expect("a JSON project");
		let Ok(doc) = Document::from_value(root.clone()) else {
			println!("{}", Value::obj(vec![("file", Value::str(file.clone())), ("refused", Value::Bool(true))]).to_json());
			continue;
		};
		let rows = cc_measure::not_measured(&doc);
		let vdoc = view_doc(&root);
		let scene = vdoc.get("scene").cloned().unwrap_or(Value::Null);
		let count = scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0).max(1.0) as u32;
		let step = (count / 12).max(1);
		let frames: Vec<u32> = (0..count).step_by(step as usize).chain([count - 1]).collect();
		let mask = cc_gpu::capture::capture_layers(SHOT_CAMERA_LAYERS);
		// the ids drawn at each sampled frame
		let mut drawn: Vec<(u32, Vec<String>)> = Vec::new();
		for &frame in &frames {
			let Ok(cam) = export_camera(&scene, &View::Timeline, frame, 320, 180) else { continue };
			let setup = cc_view::types::Setup { window: [320.0, 180.0], dpr: 1.0, canvas: [0.0, 0.0, 320.0, 180.0], buffer: [320.0, 180.0], main_pane: [0.0, 0.0, 320.0, 180.0], inset_pane: [0.0; 4], look_through_shot: true, frame_count: count };
			let cams = cc_view::types::ViewCams { editor: cam.clone(), shot: cam, look_through_shot: true };
			let draw = cc_view::scene::draw_at(&vdoc, frame, &cams, &setup, &cc_view::scene::EditorShow::default());
			let mut ids: Vec<String> = draw.light_owners.iter().filter_map(|o| o.get("sceneObjectId").and_then(Value::as_str)).map(|id| format!("light:{id}")).collect();
			for (item, info) in draw.list.items.iter().zip(&draw.info) {
				if !item.visible || info.layers & mask == 0 {
					continue;
				}
				for key in ["sceneObjectId", "characterPick"] {
					if let Some(id) = info.owner.get(key).and_then(Value::as_str) {
						ids.push(id.to_string());
					}
				}
			}
			drawn.push((frame, ids));
		}
		let shots = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		for u in rows {
			let at: Vec<Value> = drawn.iter().filter(|(_, ids)| ids.iter().any(|i| *i == u.id)).map(|(f, _)| Value::num(*f as f64)).collect();
			let lit: Vec<Value> = drawn.iter().filter(|(_, ids)| ids.iter().any(|i| *i == format!("light:{}", u.id))).map(|(f, _)| Value::num(*f as f64)).collect();
			// a shot row: whether a picture through that shot's camera is made at its first frame
			let through = if u.what == "shot" {
				let start = shots.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(u.id.as_str())).and_then(|s| s.get("startFrame")).and_then(Value::as_f64).unwrap_or(0.0) as u32;
				Value::Bool(export_camera(&scene, &View::Shot(Some(u.id.clone())), start, 320, 180).is_ok())
			} else {
				Value::Null
			};
			println!(
				"{}",
				Value::obj(vec![("file", Value::str(file.clone())), ("what", Value::str(u.what)), ("id", Value::str(u.id)), ("reason", Value::str(u.reason)), ("drawnFrames", Value::Arr(at)), ("litFrames", Value::Arr(lit)), ("shotDrawable", through), ("sampled", Value::num(drawn.len() as f64))]).to_json()
			);
		}
	}
}
