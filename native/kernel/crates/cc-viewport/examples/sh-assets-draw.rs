//! Lane sh-assets' native measure: each case project's embedded model files handed to the kernel (cc-view
//! `scene::sh_assets`), its active scene drawn at frame 0 (`cc_view::scene::draw_at`, cc-shape's meshes bound), and
//! the draw items of the case's records written as the page's draw reader writes them (`<out>/<case>.json`), with the
//! time the reads and the draw took. Pictures are not decoded natively (the page decodes them): a card draws blank
//! here, a model its colours without its pictures.
//!
//!   cargo run --release -p cc-viewport --example sh-assets-draw -- <cases dir> <out dir>
use cc_doc::json::{self, Value};
use cc_view::scene::{draw_at, summary, EditorShow};
use cc_view::types::{CamState, Setup, ViewCams};

fn cam() -> CamState {
	let mut world = [0.0; 16];
	for k in [0, 5, 10, 15] {
		world[k] = 1.0;
	}
	world[13] = 1.6;
	world[14] = 6.0;
	CamState { kind: "PerspectiveCamera".into(), position: [0.0, 1.6, 6.0], quaternion: [0.0, 0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0], world, projection: world, fov: Some(50.0), aspect: Some(1.6), near: 0.1, far: 1000.0, zoom: 1.0, ortho: None, view_offset: None }
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let (dir, out) = (std::path::Path::new(&args[0]), std::path::Path::new(&args[1]));
	std::fs::create_dir_all(out).unwrap();
	cc_viewport::list::bind();
	let cases = json::parse(&std::fs::read_to_string(dir.join("cases.json")).unwrap()).unwrap();
	let setup = Setup { window: [1600.0, 1000.0], dpr: 1.0, canvas: [0.0, 0.0, 1600.0, 1000.0], buffer: [1600.0, 1000.0], main_pane: [0.0, 0.0, 1600.0, 1000.0], inset_pane: [0.0; 4], look_through_shot: false, frame_count: 1 };
	let cams = ViewCams { editor: cam(), shot: cam(), look_through_shot: false };
	let (mut n, mut total_ms) = (0, 0.0);
	for c in cases.as_arr().unwrap() {
		let id = c.get("id").and_then(Value::as_str).unwrap();
		let project = json::parse(&std::fs::read_to_string(dir.join(format!("{id}.cclayproject"))).unwrap()).unwrap();
		let t0 = std::time::Instant::now();
		let mut read = vec![];
		for a in project.path(&["resources", "assets"]).and_then(Value::as_arr).unwrap_or(&[]) {
			let (aid, kind) = (a.get("id").and_then(Value::as_str).unwrap(), a.get("type").and_then(Value::as_str).unwrap());
			if aid.starts_with("mesh-") {
				let bytes = cc_shape::sh_assets::base64(a.get("bytes").and_then(Value::as_str).unwrap()).unwrap();
				let answer = cc_view::scene::sh_assets::put_model(aid, kind, &bytes);
				read.push(Value::obj(vec![("id", Value::str(aid)), ("ok", Value::Bool(answer.is_ok())), ("error", answer.err().map_or(Value::Null, Value::str))]));
			}
		}
		let scenes = project.get("scenes").unwrap();
		let active = scenes.get("activeSceneId").cloned().unwrap_or(Value::Null);
		let scene = scenes.get("scenes").and_then(Value::as_arr).and_then(|s| s.iter().find(|x| x.get("id") == Some(&active)).or(s.first())).cloned().unwrap();
		let doc = Value::obj(vec![("activeSceneId", active), ("scene", scene)]);
		let draw = draw_at(&doc, 0, &cams, &setup, &EditorShow::default());
		let ms = t0.elapsed().as_secs_f64() * 1e3;
		let s = summary(&draw);
		let records: Vec<&str> = c.get("records").and_then(Value::as_arr).unwrap().iter().filter_map(|r| r.get("id").and_then(Value::as_str)).collect();
		let items: Vec<Value> = s.get("items").and_then(Value::as_arr).unwrap().iter().filter(|i| i.path(&["owner", "sceneObjectId"]).and_then(Value::as_str).is_some_and(|o| records.contains(&o))).cloned().collect();
		std::fs::write(out.join(format!("{id}.json")), Value::obj(vec![("id", Value::str(id)), ("engine", Value::str("kernel-native")), ("items", Value::Arr(items)), ("read", Value::Arr(read)), ("ms", Value::Num(ms))]).to_json()).unwrap();
		n += 1;
		total_ms += ms;
	}
	let report = cc_view::scene::sh_assets::report();
	println!("{{\"cases\":{n},\"ms\":{total_ms:.1},\"held\":{}}}", report.to_json());
}
