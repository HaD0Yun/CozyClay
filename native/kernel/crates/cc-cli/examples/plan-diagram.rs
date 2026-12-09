//! The kernel's plan (cc_viewport::tool_picture::plan_diagram, the Studio's plan diagram) of the documents of a
//! picture corpus, for the measure against the Studio's own (src/plan-diagram.js through capture_plan_png). No GPU.
//!
//!   cargo run --release -p cc-cli --example plan-diagram -- <corpus dir> <out dir> [id,id,...]
//!
//! `<corpus dir>` holds plan.json ({ docs: [{ id, look, frames }] }) and docs/<id>.json. Each document is drawn in its
//! look (the launch value the page was started with). Writes <out>/<id>-f<frame>.png (1280 x 720) and
//! <out>/kernel.jsonl ({ key, ops, layout, ms, cameraMs }): the canvas calls, the layout, the milliseconds of the
//! diagram and of finding its camera alone.
use cc_doc::json::{self, Value};
use cc_viewport::tool_picture::plan_diagram::{document_plan, plan_camera_at};
use std::io::Write;

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let (corpus, out) = (&args[0], &args[1]);
	let only: Option<Vec<String>> = args.get(2).map(|s| s.split(',').map(String::from).collect());
	std::fs::create_dir_all(out).unwrap();
	let plan = json::parse(&std::fs::read_to_string(format!("{corpus}/plan.json")).unwrap()).unwrap();
	let mut lines = std::fs::File::create(format!("{out}/kernel.jsonl")).unwrap();
	for d in plan.get("docs").and_then(Value::as_arr).unwrap() {
		let id = d.get("id").and_then(Value::as_str).unwrap();
		if only.as_ref().is_some_and(|o| !o.iter().any(|x| x == id)) {
			continue;
		}
		let look = d.get("look").and_then(Value::as_str).unwrap_or("");
		cc_view::scene::figure::set_launch_value(Some((look, "")));
		let doc = json::parse(&std::fs::read_to_string(format!("{corpus}/docs/{id}.json")).unwrap()).unwrap();
		for f in d.get("frames").and_then(Value::as_arr).unwrap() {
			let frame = f.as_f64().unwrap() as u32;
			let key = format!("{id}-f{frame}");
			// the camera alone, timed (document_plan finds it again)
			let t = std::time::Instant::now();
			let scene = cc_viewport::picture::view_doc(&doc).get("scene").cloned().unwrap_or(Value::Null);
			let _ = plan_camera_at(&scene, frame, 1280, 720);
			let camera_ms = t.elapsed().as_secs_f64() * 1000.0;
			let t = std::time::Instant::now();
			let line = match document_plan(&doc, frame, 1280, 720, true) {
				Ok((canvas, layout)) => {
					let ms = t.elapsed().as_secs_f64() * 1000.0;
					std::fs::write(format!("{out}/{key}.png"), cc_gpu::png::encode_rgba(1280, 720, &canvas.rgba)).unwrap();
					Value::obj(vec![("key", Value::str(key)), ("ops", Value::Arr(canvas.log.unwrap_or_default())), ("layout", layout.to_value()), ("ms", Value::Num(ms)), ("cameraMs", Value::Num(camera_ms))])
				}
				Err(e) => Value::obj(vec![("key", Value::str(key)), ("error", Value::str(e.message()))]),
			};
			writeln!(lines, "{}", line.to_json()).unwrap();
		}
	}
}
