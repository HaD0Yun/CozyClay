//! Milliseconds per 1280 x 720 frame for a set of 12, 100 and 1000 boxes (plus four people), through one keyed shot
//! camera that sees the whole set.
//!   cargo run --release -p cc-render --example bench

use cc_doc::json::{self, Value};
use cc_doc::model::{Document, Form};
use cc_render::{encode_png, render, RenderRequest, View};

fn scene(boxes: usize) -> Document {
	let mut doc = Document::new_project(Form::Box);
	let side = (boxes as f64).sqrt().ceil() as usize;
	let spacing = 16.0 / side as f64;
	let mut objects = Vec::new();
	for i in 0..boxes {
		let (gx, gz) = ((i % side) as f64, (i / side) as f64);
		let (w, h) = (spacing * 0.6, 0.3 + ((i * 7) % 11) as f64 * 0.15);
		let text = format!(
			r##"{{"id":"sculpt-k{n}","name":"b{n}","renderer":"sculpt","x":{x},"y":0,"z":{z},"rot":{rot},"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#c2c6c8","parent":null,"recipe":{{"version":1,"parts":[{{"id":"b1","shape":"box","size":[{w},{h},{w}],"position":[0,{hy},0],"rotation":[0,0,0],"color":"#{c:06x}","roundness":0.1}}]}}}}"##,
			n = i + 1,
			x = -8.0 + (gx + 0.5) * spacing,
			z = -8.0 + (gz + 0.5) * spacing,
			rot = (i * 37 % 180) as f64 - 90.0,
			hy = h / 2.0,
			c = (i * 2654435761usize) & 0xffffff,
		);
		objects.push(json::parse(&text).unwrap());
	}
	let people: Vec<Value> = (0..4).map(|i| json::parse(&format!(r#"{{"id":"character-k{}","model":"proxy-figure","posture":"{}","x":{},"y":0,"z":{},"rot":{},"scale":1,"tint":null,"hidden":false,"layer":{{"waypoints":[]}}}}"#, i + 1, ["stand", "sit", "lie", "stand"][i], i as f64 - 1.5, 3.0 - i as f64, i * 45)).unwrap()).collect();
	let shot = json::parse(r#"{"version":8,"frameCount":240,"waypoints":[],"shots":[{"id":"shot-k1","name":"wide","startFrame":0,"endFrame":239,"cameraKeys":[{"id":"camera-key-k1","frame":0,"framing":{"pos":{"x":0,"y":9,"z":17},"yaw":0,"pitch":-0.5,"fovDeg":50}}],"camera":{"mode":"keys"}}]}"#).unwrap();
	let s = doc.scene_mut().unwrap();
	s.set("objects", Value::Arr(objects));
	s.set("shotDocument", shot);
	s.get_mut("stage").unwrap().set("characters", Value::Arr(people));
	Document::parse(&doc.to_json()).unwrap()
}

fn main() {
	for boxes in [12usize, 100, 1000] {
		let doc = scene(boxes);
		let request = RenderRequest { view: View::Shot("shot-k1".into()), frame: 0, width: 1280, height: 720 };
		let image = render(&doc, &request).unwrap();
		let mut times = Vec::new();
		let mut png_times = Vec::new();
		for _ in 0..7 {
			let t = std::time::Instant::now();
			let image = render(&doc, &request).unwrap();
			times.push(t.elapsed().as_secs_f64() * 1000.0);
			let t = std::time::Instant::now();
			let _ = encode_png(&image);
			png_times.push(t.elapsed().as_secs_f64() * 1000.0);
		}
		times.sort_by(|a, b| a.partial_cmp(b).unwrap());
		png_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
		let bytes = encode_png(&image).len();
		if let Some(dir) = std::env::args().nth(1) {
			std::fs::write(format!("{dir}/bench-{boxes}.png"), encode_png(&image)).unwrap();
		}
		let t = std::time::Instant::now();
		let facts = cc_measure::facts(&doc, &cc_measure::MeasureOptions::default()).unwrap();
		let measure_ms = t.elapsed().as_secs_f64() * 1000.0;
		println!("{boxes} boxes + 4 people: measure (every fact, {} facts) {measure_ms:.0} ms", facts.len());
		println!("{boxes} boxes + 4 people, 1280x720: render median {:.1} ms (min {:.1}, max {:.1}); PNG encode median {:.1} ms, {} bytes", times[3], times[0], times[6], png_times[3], bytes);
	}
}
