//! The port's frames of a JS run (PORT-PICTURE.md, "Measure"): every capture of `<js run>` drawn by cc-gpu from its
//! dump, written as `<out>/<doc>/<name>.png` beside the JS layout, for `tools/oracle/picture/compare.mjs`.
//!   cargo run -j 2 --release -p cc-gpu --example picture-oracle -- <js run> <out> [<name substring>]
//! Prints one line per capture (drawn, or why not) and a count. Map file.
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::{Output, Renderer, Target};
use cc_gpu::trace::{captures, Capture};
use cc_gpu::Gpu;
use std::path::PathBuf;

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	if args.len() < 2 {
		eprintln!("usage: picture-oracle <js run> <out> [<name substring>]");
		std::process::exit(2);
	}
	let (run, out) = (PathBuf::from(&args[0]), PathBuf::from(&args[1]));
	let only = args.get(2).cloned();
	let gpu = Gpu::headless().expect("a GPU device");
	println!("device {:?}", gpu.info());
	let mut renderer = GpuRenderer::new(gpu);
	let (mut drawn, mut failed) = (0, 0);
	for (doc, name) in captures(&run) {
		if only.as_ref().is_some_and(|o| !format!("{doc}/{name}").contains(o.as_str())) {
			continue;
		}
		let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
			let capture = Capture::load(&run, &doc, &name)?;
			let (list, _extra) = cc_gpu::from_trace::draw_list(&capture)?;
			let target = capture.dump.as_ref().and_then(|d| d.target.as_ref()).map(|t| Target { width: t.num("width").unwrap_or(1920.0) as u32, height: t.num("height").unwrap_or(1080.0) as u32 }).unwrap_or(Target { width: 1920, height: 1080 });
			let output = match capture.pass.as_deref() {
				Some("depth") => Output::Depth,
				Some("normal") => Output::Normal,
				_ => Output::Color,
			};
			let pixels = renderer.render(&list, target, output).map_err(|e| e.0)?;
			std::fs::create_dir_all(out.join(&doc)).map_err(|e| e.to_string())?;
			std::fs::write(out.join(&doc).join(format!("{name}.png")), cc_gpu::png::encode_rgba(pixels.width, pixels.height, &pixels.rgba)).map_err(|e| e.to_string())
		}));
		match result {
			Ok(Ok(())) => {
				drawn += 1;
				println!("{doc}/{name} drawn");
			}
			Ok(Err(why)) => {
				failed += 1;
				println!("{doc}/{name} not drawn: {why}");
			}
			Err(p) => {
				failed += 1;
				let why = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
				println!("{doc}/{name} not drawn: {why}");
			}
		}
	}
	println!("{drawn} drawn, {failed} not");
}
