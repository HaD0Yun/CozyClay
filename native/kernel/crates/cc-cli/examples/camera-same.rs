//! A given camera (renderFrameBuffer's view, `render { view: "camera" }`) placed where the frame's export camera
//! stands draws the frame's picture: per document and frame, the timeline's picture and the given camera's, both on
//! the GPU, compared byte for byte and by the picture measure (PORT-FULL.md 4). Lane plan-picture's measure.
//!
//! Also per frame: `only` listing every object and "character" draws the same bytes (`onlyAllEqual`), and `fade` of
//! every object (`fadeAllEqual`: false wherever an object is in the picture).
//!
//!   cargo run -j 2 --release -p cc-cli --example camera-same -- <frames a,b,...> <project file>...
use cc_doc::json::{self, Value};
use cc_viewport::picture::{export_camera, view_doc, Picture, View};
use cc_viewport::tool_picture::Given;

fn measure(a: &[u8], b: &[u8]) -> (bool, f64, f64) {
	let n = a.len() / 4;
	let (mut within, mut sum) = (0usize, 0f64);
	for i in 0..n {
		let d = (0..3).map(|k| (a[i * 4 + k] as i32 - b[i * 4 + k] as i32).abs()).max().unwrap_or(0);
		if d <= 8 {
			within += 1;
		}
		sum += d as f64;
	}
	let (share, mean) = (within as f64 / n as f64, sum / n as f64);
	(share >= 0.99 && mean <= 2.0, share, mean)
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let frames: Vec<u32> = args[0].split(',').map(|f| f.parse().expect("a frame number")).collect();
	let mut pictures = cc_cli::pictures::GpuPictures::new();
	for file in &args[1..] {
		let doc = json::parse(&std::fs::read_to_string(file).expect("a readable file")).expect("a JSON project");
		let scene = view_doc(&doc).get("scene").cloned().unwrap_or(Value::Null);
		for &frame in &frames {
			let (width, height) = (480, 270);
			let row = |fields: Vec<(&str, Value)>| println!("{}", Value::obj([vec![("file", Value::str(file.clone())), ("frame", Value::num(frame as f64))], fields].concat()).to_json());
			let cam = match export_camera(&scene, &View::Timeline, frame, width, height) {
				Ok(c) => c,
				Err(e) => {
					row(vec![("refused", Value::str(e.message()))]);
					continue;
				}
			};
			let given = Given { eye: cam.position, quaternion: cam.quaternion, fov_deg: cam.fov.unwrap_or(50.0), near: Some(cam.near), far: Some(cam.far), fade: Vec::new(), only: None };
			// every scene object's id and the closeup's word for a figure: `only` keeps everything, `fade` thins every object
			let ids: Vec<String> = scene.get("objects").and_then(Value::as_arr).map(|a| a.iter().filter_map(|o| o.get("id").and_then(Value::as_str).map(String::from)).collect()).unwrap_or_default();
			let keep_all = Given { only: Some([ids.clone(), vec!["character".to_string()]].concat()), ..given.clone() };
			let fade_all = Given { fade: ids.clone(), ..given.clone() };
			let shot = pictures.draw_one(&doc, &Picture { frame, view: View::Timeline, width, height, toon: true });
			let through = pictures.draw_one(&doc, &Picture { frame, view: View::Camera(given), width, height, toon: true });
			let kept = pictures.draw_one(&doc, &Picture { frame, view: View::Camera(keep_all), width, height, toon: true });
			let faded = pictures.draw_one(&doc, &Picture { frame, view: View::Camera(fade_all), width, height, toon: true });
			match (shot, through) {
				(Ok(a), Ok(b)) => {
					let (pass, share, mean) = measure(&a, &b);
					let kept_equal = kept.as_ref().map(|k| *k == a).unwrap_or(false);
					let faded_equal = faded.as_ref().map(|f| *f == a).unwrap_or(false);
					row(vec![("bytesEqual", Value::Bool(a == b)), ("pass", Value::Bool(pass)), ("within", Value::num(share)), ("mean", Value::num(mean)), ("objects", Value::num(ids.len() as f64)), ("onlyAllEqual", Value::Bool(kept_equal)), ("fadeAllEqual", Value::Bool(faded_equal))]);
				}
				(a, b) => row(vec![("refused", Value::str(format!("{:?} / {:?}", a.err().map(|e| e.message), b.err().map(|e| e.message))))]),
			}
		}
	}
}
