//! The page list's measure: every recorded show of a furniture corpus (`<dir>/<doc>/<show>.json`, `{ setup, state,
//! draw }`, or `{ setup, before, inputs, draw }` from tools/oracle/bind/edit-gizmo.mjs) opened in the viewport session
//! with cc-shape's meshes bound, its gestures given to `Studio::input` (the measure show: the tool on, then the two
//! presses furniture.mjs made at 40 %, 62 % and 60 %, 66 % of the main pane, after its Escape), and the session's whole draw
//! (`Studio::draw`, what `view.draw` answers) written to `<out>/<doc>/<show>.json` for
//! tools/oracle/bind/session-compare.mjs.
//!
//!   cargo run -j 2 --release -p cc-viewport --example page-list -- <shows dir> <out dir>
use cc_doc::json::Value;
use cc_view::oracle::{parse_setup, parse_state, read_json, state_value};
use cc_view::page::session::Studio;
use cc_view::types::{Button, Input, KeyKind, MouseKind};

fn press(s: &mut Studio, x: f64, y: f64, kind: MouseKind) {
	let (button, buttons) = if kind == MouseKind::Moved { (Button::None, 0) } else { (Button::Left, if kind == MouseKind::Pressed { 1 } else { 0 }) };
	s.input(&Input::Mouse { kind, x, y, button, buttons, click_count: if kind == MouseKind::Moved { 0 } else { 1 }, modifiers: 0 });
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let (dir, out) = (std::path::Path::new(&args[0]), std::path::Path::new(&args[1]));
	cc_viewport::list::bind();
	let mut docs: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("done.json").exists()).collect();
	docs.sort();
	let (mut shows, mut ms, mut mounted) = (0, 0.0, 0usize);
	for doc in &docs {
		let od = out.join(doc.file_name().unwrap());
		std::fs::create_dir_all(&od).unwrap();
		let mut files: Vec<_> = std::fs::read_dir(doc).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json") && !p.ends_with("done.json")).collect();
		files.sort();
		for file in files {
			let show = read_json(&file);
			let setup = parse_setup(show.get("setup").unwrap());
			let seed = show.get("before").filter(|b| !b.is_null()).or(show.get("state")).unwrap();
			let t0 = std::time::Instant::now();
			let mut s = Studio::seeded(&setup, &parse_state(seed, None));
			let inputs = show.get("inputs").and_then(Value::as_arr).unwrap_or(&[]);
			for i in inputs {
				let (x, y) = (i.get("x").and_then(Value::as_f64).unwrap_or(0.0), i.get("y").and_then(Value::as_f64).unwrap_or(0.0));
				let kind = match i.get("type").and_then(Value::as_str) {
					Some("mousePressed") => MouseKind::Pressed,
					Some("mouseReleased") => MouseKind::Released,
					_ => MouseKind::Moved,
				};
				press(&mut s, x, y, kind);
			}
			if !inputs.is_empty() {
				s.settle();
			}
			if show.get("show").and_then(Value::as_str) == Some("measure") {
				// furniture.mjs: Escape after the last pick (the selection the presses start from), then the tool on
				for kind in [KeyKind::Down, KeyKind::Up] {
					s.input(&Input::Key { kind, code: "Escape".into(), key: "Escape".into(), modifiers: 0 });
				}
				s.set_viewport_tool("measure", true);
				let pane = setup.main_pane;
				for (fx, fy) in [(0.4, 0.62), (0.6, 0.66)] {
					let (x, y) = ((pane[0] + pane[2] * fx).round(), (pane[1] + pane[3] * fy).round());
					press(&mut s, x, y, MouseKind::Pressed);
					press(&mut s, x, y, MouseKind::Released);
				}
			}
			let draw = s.draw();
			mounted += cc_view::furniture::mounted(&cc_view::furniture::Ctx { studio: &s, draw: &cc_view::page::session::view_draw(&s) }).pieces().map(|p| p.records.len()).sum::<usize>();
			ms += t0.elapsed().as_secs_f64() * 1e3;
			std::fs::write(od.join(file.file_name().unwrap()), Value::obj(vec![("draw", draw), ("state", state_value(&s.state()))]).to_json()).unwrap();
			shows += 1;
		}
	}
	// the sign only when the session's draw carried furniture
	let sign = if mounted > 0 { format!("\"sign\":\"{}\",", cc_view::furniture::SIGN) } else { String::new() };
	println!("{{{sign}\"shows\":{shows},\"furnitureItems\":{mounted},\"ms\":{ms:.0}}}");
}
