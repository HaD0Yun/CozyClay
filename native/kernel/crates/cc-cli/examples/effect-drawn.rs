//! What the kernel's video draws of a document's effects and sculpts: for each project file and frame, the draw
//! list of the whole timeline's picture (cc_viewport::picture::picture_draw, the chain `cozykernel video` draws)
//! read for its effect meshes (the instance count of each effect program) and its sculpt meshes (the binding's
//! report). No GPU: the list only. Lane lang-effect's measure.
//!
//!   cargo run -j 2 --release -p cc-cli --example effect-drawn -- <frames a,b,...> <project file>...
//!
//! Prints one JSON line per file: { file, frames: [{ frame, particles, ribbons }], sculptMeshes, sculptMissing }.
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
					rows.push(Value::obj(vec![("frame", Value::num(frame as f64)), ("particles", Value::num(particles as f64)), ("ribbons", Value::num(ribbons as f64))]));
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
