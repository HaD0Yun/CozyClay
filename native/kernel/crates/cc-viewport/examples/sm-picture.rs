//! Sculpt mode's turntable picture natively, by the same code path the page's module runs (sm_picture.rs over
//! list.rs, cc-gpu's draw loop; only the read-back differs).
//!
//!   cargo run --release -p cc-viewport --example sm-picture -- <dump.json> <out.png> [light|dark] [<part id>]
//!
//! `dump.json` holds what the page had in Sculpt mode: `{ setup, state, chrome, stage }` (`setup`: view-page.js
//! readSetup(), `state`: the session's `view.state`, `chrome`: readChrome() with the canvas's rect, `stage`:
//! `sculptPicture.state`). The session is seeded from it, the stage opened with its props, and the picture written.
use cc_doc::json::{self, Value};
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::{Output, Renderer};

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let dump = json::parse(&std::fs::read_to_string(&args[0]).expect("dump")).expect("dump json");
	let out = &args[1];
	cc_viewport::list::bind();
	let stage = dump.get("stage").cloned().unwrap_or(Value::Null);
	let mut params = vec![
		("view", Value::str("native")),
		("target", stage.get("target").cloned().unwrap_or(Value::Null)),
		("light", stage.get("light").cloned().unwrap_or(Value::Bool(true))),
		("busy", Value::Bool(false)),
		("framing", stage.get("framing").cloned().unwrap_or(Value::Null)),
		("selected", stage.get("selected").cloned().unwrap_or(Value::Null)),
		("selectColor", stage.get("selectColor").cloned().unwrap_or(Value::str(""))),
		("chrome", dump.get("chrome").cloned().unwrap_or(Value::Null)),
		("now", Value::Num(0.0)),
	];
	if let Some(theme) = args.get(2) {
		params.retain(|(k, _)| *k != "light");
		params.push(("light", Value::Bool(theme == "light")));
	}
	if let Some(part) = args.get(3) {
		params.retain(|(k, _)| *k != "selected");
		params.push(("selected", Value::obj(vec![("partId", Value::str(part.clone())), ("mirrored", Value::Bool(false))])));
	}
	cc_view::page::surface::call("view.open", &Value::obj(vec![("view", Value::str("native")), ("setup", dump.get("setup").cloned().expect("setup")), ("state", dump.get("state").cloned().expect("state"))])).expect("view.open");
	let opened = cc_viewport::sm_picture::call("sculptPicture.open", &Value::obj(params)).expect("open");
	let (list, report, frame) = cc_view::page::surface::with_view("native", |s| cc_viewport::sm_picture::stage_list("native", s)).expect("session").expect("stage");
	let gpu = cc_gpu::Gpu::headless().expect("a GPU device");
	let mut renderer = GpuRenderer::new(gpu);
	let t = std::time::Instant::now();
	let pixels = renderer.render(&list, frame.drawn, Output::Color).expect("render");
	// the shown window of the drawn target (paint.rs `cut`)
	let (w, h) = (frame.shown.width, frame.shown.height);
	let mut rgba = vec![0u8; (w * h * 4) as usize];
	for y in 0..h.min(pixels.height.saturating_sub(frame.y)) {
		let n = (w.min(pixels.width.saturating_sub(frame.x)) * 4) as usize;
		let s = (((y + frame.y) * pixels.width + frame.x) * 4) as usize;
		rgba[(y * w * 4) as usize..(y * w * 4) as usize + n].copy_from_slice(&pixels.rgba[s..s + n]);
	}
	let pixels = cc_gpu::frame::Pixels { width: w, height: h, rgba };
	std::fs::write(out, cc_gpu::png::encode_rgba(pixels.width, pixels.height, &pixels.rgba)).expect("write png");
	let state = cc_viewport::sm_picture::call("sculptPicture.state", &Value::obj(vec![("view", Value::str("native"))])).expect("state");
	println!("{} {}x{} in {:.0} ms; opened {}; state {}; report {}", cc_viewport::sm_picture::SIGN, pixels.width, pixels.height, t.elapsed().as_secs_f64() * 1000.0, opened.to_json().len(), state.to_json(), report.to_value().to_json());
}
