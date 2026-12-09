//! What the kernel's video draws of a document's effects and sculpts: for each project file and frame, the draw
//! list of the whole timeline's picture (cc_viewport::picture::picture_draw, the chain `cozykernel video` draws)
//! read for its effect meshes (the instance count of each effect program) and its sculpt meshes (the binding's
//! report). No GPU: the list only. Lane lang-effect's measure.
//!
//!   cargo run -j 2 --release -p cc-cli --example effect-drawn -- <frames a,b,...> <project file>...
//!
//! Prints one JSON line per file: { file, frames: [{ frame, particles, ribbons, sum }], sculptMeshes, sculptMissing };
//! `sum` adds every drawn particle's x + y + z and every ribbon quad's a0 + b0 corners, as the picture chain's take
//! evaluates them (crate cc-gpu `evaluate_effects` on `page_scene`), to compare places with the JS.
use cc_doc::json::{self, Value};
use cc_gpu::frame::{Material, Param};
use cc_gpu::graph::effect_programs::{PARTICLES, RIBBONS};
use cc_viewport::picture::{picture_draw, Picture, View};

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let frames: Vec<u32> = args[0].split(',').map(|f| f.parse().expect("a frame number")).collect();
	for file in &args[1..] {
		let doc = json::parse(&std::fs::read_to_string(file).expect("a readable file")).expect("a JSON project");
		let mut rows = Vec::new();
		let mut sculpt = (0usize, Vec::new());
		for &frame in &frames {
			let picture = Picture { frame, view: View::Timeline, width: 320, height: 180, toon: true };
			match picture_draw(&doc, &picture) {
				Ok((list, report)) => {
					let mut count = |program: &str| -> i64 {
						list.materials
							.iter()
							.filter_map(|m| match m {
								Material::Program { program: p, uniforms, .. } if p == program => uniforms.iter().find(|(k, _)| k == "count").and_then(|(_, v)| if let Param::Int(n) = v { Some(*n as i64) } else { None }),
								_ => None,
							})
							.max()
							.unwrap_or(0)
					};
					let (particles, ribbons) = (count(PARTICLES), count(RIBBONS));
					let objects = picture_objects(&doc);
					let take = cc_gpu::effects::Take { frame_count: doc_frames(&doc), fps: 24.0, tracks: Some(cc_gpu::effect_meshes::object_tracks_of(&doc)) };
					let (records, scene) = cc_gpu::effect_meshes::page_scene(&objects, take);
					let (_, drawn) = cc_gpu::effects::evaluate_effects(&records, &scene, frame as f64, None);
					let sum: f64 = drawn
						.iter()
						.map(|d| match d {
							cc_gpu::effects::Drawn::Particle { x, y, z, .. } => x + y + z,
							cc_gpu::effects::Drawn::Segment { a0, b0, .. } => a0.iter().chain(b0).sum(),
						})
						.sum();
					rows.push(Value::obj(vec![("frame", Value::num(frame as f64)), ("particles", Value::num(particles as f64)), ("ribbons", Value::num(ribbons as f64)), ("sum", Value::num(sum))]));
					if frame == frames[0] {
						sculpt = (report.sculpt_meshes, report.sculpt_missing.clone());
					}
				}
				Err(e) => rows.push(Value::obj(vec![("frame", Value::num(frame as f64)), ("refused", Value::str(e.message()))])),
			}
		}
		let missing = Value::Obj(sculpt.1.iter().map(|(k, n)| (k.clone(), Value::num(*n as f64))).collect());
		println!("{}", Value::obj(vec![("file", Value::str(file.clone())), ("frames", Value::Arr(rows)), ("sculptMeshes", Value::num(sculpt.0 as f64)), ("sculptMissing", missing)]).to_json());
	}
}

/// The active scene's objects, as the picture chain reads them (cc_viewport::picture::view_doc).
fn picture_objects(doc: &Value) -> Vec<Value> {
	cc_viewport::picture::view_doc(doc).path(&["scene", "objects"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default()
}

/// The shot document's length (360 when it says none), as the picture chain's take reads it.
fn doc_frames(doc: &Value) -> f64 {
	cc_viewport::picture::view_doc(doc).path(&["scene", "shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0)
}
