//! What the plan draws, against what the whole timeline's picture draws of the same document at the same frame: the
//! plan is the picture chain seen from above (cc_viewport::tool_picture), so both lists should hold the same
//! records, sculpt parts and effects. Per frame: the records with a visible item in each list, the sculpt part
//! meshes given (the binding's report), and the particles and ribbons of the effect programs. No GPU: the lists only.
//! Lane plan-picture's measure.
//!
//!   cargo run -j 2 --release -p cc-cli --example plan-drawn -- <frames a,b,...> <project file>...
//!
//! Prints one JSON line per file and frame: { file, frame, plan: {...}, picture: {...}, same } or { refused }.
use cc_doc::json::{self, Value};
use cc_gpu::frame::{DrawList, Layer, Material, Param};
use cc_gpu::graph::effect_programs::{PARTICLES, RIBBONS};
use cc_viewport::picture::{export_camera, picture_draw, view_doc, Picture, View};
use cc_viewport::tool_picture::owner_id;
use cc_view::scene::EditorShow;
use cc_view::types::{Setup, ViewCams};

fn count(list: &DrawList, program: &str) -> i64 {
	list.materials
		.iter()
		.filter_map(|m| match m {
			Material::Program { program: p, uniforms, .. } if p == program => uniforms.iter().find(|(k, _)| k == "count").and_then(|(_, v)| if let Param::Int(n) = v { Some(*n as i64) } else { None }),
			_ => None,
		})
		.max()
		.unwrap_or(0)
}

/// The records with an item the picture draws (visible, on the picture's layers), by the pick of cc-view's draw.
fn records(doc: &Value, picture: &Picture, list: &DrawList) -> Vec<String> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").cloned().unwrap_or(Value::Null);
	let Ok(cam) = export_camera(&scene, &picture.view, picture.frame, picture.width, picture.height) else { return Vec::new() };
	let (w, h) = (picture.width as f64, picture.height as f64);
	let setup = Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: 360 };
	let cams = ViewCams { editor: cam.clone(), shot: cam, look_through_shot: true };
	let draw = cc_view::scene::draw_at(&vdoc, picture.frame, &cams, &setup, &EditorShow::default());
	let mut out: Vec<String> = list
		.items
		.iter()
		.filter(|i| i.visible && i.layer != Layer::ViewOnly)
		.filter_map(|i| draw.info.get((i.pick.0 as usize).checked_sub(1)?).and_then(|info| owner_id(&info.owner)).map(String::from))
		.collect();
	out.sort();
	out.dedup();
	out
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let frames: Vec<u32> = args[0].split(',').map(|f| f.parse().expect("a frame number")).collect();
	for file in &args[1..] {
		let doc = json::parse(&std::fs::read_to_string(file).expect("a readable file")).expect("a JSON project");
		let kernel_doc = match cc_doc::Document::from_value(doc.clone()) {
			Ok(d) => d,
			Err(e) => {
				println!("{}", Value::obj(vec![("file", Value::str(file.clone())), ("refused", Value::str(e.message))]).to_json());
				continue;
			}
		};
		for &frame in &frames {
			let (width, height) = (960, 540);
			let fit = match cc_kernel::plan_frame(&kernel_doc, frame, width, height) {
				Ok(f) => f,
				Err(e) => {
					println!("{}", Value::obj(vec![("file", Value::str(file.clone())), ("frame", Value::num(frame as f64)), ("refused", Value::str(e.message))]).to_json());
					continue;
				}
			};
			let one = |view: View| -> Value {
				let picture = Picture { frame, view, width, height, toon: true };
				match picture_draw(&doc, &picture) {
					Ok((list, report)) => Value::obj(vec![
						("records", Value::Arr(records(&doc, &picture, &list).into_iter().map(Value::Str).collect())),
						("sculptMeshes", Value::num(report.sculpt_meshes as f64)),
						("sculptMissing", Value::num(report.sculpt_missing.iter().map(|(_, n)| *n as f64).sum())),
						("particles", Value::num(count(&list, PARTICLES) as f64)),
						("ribbons", Value::num(count(&list, RIBBONS) as f64)),
						("projection", Value::str(if matches!(list.camera.projection, cc_gpu::frame::Projection::Orthographic { .. }) { "orthographic" } else { "perspective" })),
					]),
					Err(e) => Value::obj(vec![("refused", Value::str(e.message()))]),
				}
			};
			let (plan, picture) = (one(View::Plan(Some(fit))), one(View::Timeline));
			let keys = ["records", "sculptMeshes", "sculptMissing", "particles", "ribbons"];
			let same = keys.iter().all(|k| plan.get(k) == picture.get(k));
			println!("{}", Value::obj(vec![("file", Value::str(file.clone())), ("frame", Value::num(frame as f64)), ("same", Value::Bool(same)), ("plan", plan), ("picture", picture)]).to_json());
		}
	}
}
