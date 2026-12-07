//! The picture check without a browser: every fixture's shots at their first, middle and last frame, and a plan,
//! as PNG files.
//!   cargo run --release -p cc-render --example pictures -- <out dir>

use cc_doc::model::Document;
use cc_render::{encode_png, render, RenderRequest, View};

const FIXTURES: [&str; 7] = ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap", "06-human-carried", "07-empty"];

fn main() {
	let out = std::env::args().nth(1).expect("out dir");
	std::fs::create_dir_all(&out).unwrap();
	for name in FIXTURES {
		let text = std::fs::read_to_string(format!("{}/../../fixtures/{name}.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap();
		let doc = Document::parse(&text).unwrap();
		let plan = render(&doc, &RenderRequest { view: View::Plan, frame: 0, width: 640, height: 360 }).unwrap();
		std::fs::write(format!("{out}/{name}-plan-f0.png"), encode_png(&plan)).unwrap();
		for shot in doc.shots() {
			let (a, b) = (shot.start_frame as u32, shot.end_frame as u32);
			for frame in [a, (a + b) / 2, b] {
				match render(&doc, &RenderRequest { view: View::Shot(shot.id.clone()), frame, width: 640, height: 360 }) {
					Ok(image) => std::fs::write(format!("{out}/{name}-{}-f{frame}.png", shot.name.replace(" ", "-")), encode_png(&image)).unwrap(),
					Err(e) => eprintln!("{name} {} f{frame}: {}", shot.name, e.message),
				}
			}
		}
	}
}
