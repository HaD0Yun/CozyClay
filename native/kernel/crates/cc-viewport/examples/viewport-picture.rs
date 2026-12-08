//! The viewport's picture natively, by the same code path the page's module runs (paint.rs over list.rs, cc-gpu's draw
//! loop; only the read-back differs: the device waits here, the browser maps asynchronously in the page).
//!
//!   cargo run -j 2 --release -p cc-viewport --example viewport-picture -- <frames dir> [<only name>]
//!
//! Each folder of `<frames dir>` that holds `setup.json` and `state.json` (the screen oracle's page.js SETUP and
//! STATE, read off the three.js page by tools/viewport-sheet.mjs) gets `kernel.png` (the session's picture at the
//! main pane's size) and `kernel.json` (the paint's record). Prints one line per frame and the sign.
use cc_gpu::device::GpuRenderer;
use cc_view::oracle;
use cc_view::page::session::Studio;
use cc_viewport::paint::{paint_native, Painted};
use std::path::Path;

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let dir = Path::new(args.first().expect("usage: viewport-picture <frames dir> [<only>]"));
	let only = args.get(1);
	cc_viewport::list::bind();
	let gpu = cc_gpu::Gpu::headless().expect("a GPU device");
	let info = gpu.info();
	println!("device {} {} ({})", info.backend, info.name, info.driver);
	let mut renderer = GpuRenderer::new(gpu);
	let mut names: Vec<_> = std::fs::read_dir(dir).expect("frames dir").filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
	names.sort();
	let (mut done, mut failed) = (0, 0);
	for name in names {
		if only.is_some_and(|o| !name.contains(o.as_str())) {
			continue;
		}
		let at = dir.join(&name);
		if !at.join("setup.json").exists() || !at.join("state.json").exists() {
			continue;
		}
		let setup = oracle::parse_setup(&oracle::read_json(&at.join("setup.json")));
		let state = oracle::parse_state(&oracle::read_json(&at.join("state.json")), None);
		let t = std::time::Instant::now();
		let studio = Studio::seeded(&setup, &state);
		match paint_native(&mut renderer, &studio) {
			Ok(Painted { pixels, report, skipped }) => {
				let ms = t.elapsed().as_secs_f64() * 1000.0;
				std::fs::write(at.join("kernel.png"), cc_gpu::png::encode_rgba(pixels.width, pixels.height, &pixels.rgba)).expect("write png");
				let mut rec = Painted::info(&report, &skipped, cc_gpu::frame::Target { width: pixels.width, height: pixels.height });
				rec.set("ms", cc_doc::json::Value::Num(ms));
				std::fs::write(at.join("kernel.json"), rec.to_json()).expect("write json");
				println!("{name}: {} x {} in {ms:.0} ms; {}", pixels.width, pixels.height, report.to_value().to_json());
				done += 1;
			}
			Err(e) => {
				println!("{name}: refused: {e}");
				std::fs::write(at.join("kernel.json"), cc_doc::json::Value::obj(vec![("error", cc_doc::json::Value::str(e))]).to_json()).ok();
				failed += 1;
			}
		}
	}
	println!("{}: {done} painted, {failed} refused", cc_viewport::SIGN);
}
