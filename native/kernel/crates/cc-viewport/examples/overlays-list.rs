//! The overlays' measure (lane page-overlays): every show recorded by tools/oracle/bind/overlays-record.mjs
//! (`<dir>/<doc>/<show>.json`, `{ show, look, setup, state, draw, overlay }`) opened in the viewport session with the
//! page's overlay state the show turned on handed over as the page's bind slot hands it (`view.event` `overlays`,
//! `view.launch` for the look), and the session's whole draw (`Studio::draw`, what `view.draw` answers) written to
//! `<out>/<doc>/<show>.json` with the overlays' own numbers (ghost entries, each shown slot's bones) for
//! tools/oracle/bind/overlays-compare.mjs. With `--paint`, also the session's picture (`<show>.png`, cc-gpu natively).
//!
//!   cargo run -j 2 --release -p cc-viewport --example overlays-list -- <shows dir> <out dir> [--paint] [--stubs]
use cc_doc::json::Value;
use cc_view::oracle::{parse_setup, parse_state, read_json};
use cc_view::page::session::Studio;

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let (dir, out) = (std::path::Path::new(&args[0]), std::path::Path::new(&args[1]));
	let paint = args.iter().any(|a| a == "--paint");
	// --stubs: the page tells the session nothing of its overlays nor its launch look (the base: no overlay state, and
	// the page module never handed its look over)
	let stubs = args.iter().any(|a| a == "--stubs");
	cc_viewport::list::bind();
	cc_viewport::overlays::bind();
	let mut renderer = paint.then(|| cc_gpu::device::GpuRenderer::new(cc_gpu::Gpu::headless().expect("a GPU device")));
	let mut docs: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("done.json").exists()).collect();
	docs.sort();
	let (mut shows, mut ms, mut drawn) = (0, 0.0, 0usize);
	let mut look_set: Option<String> = None;
	for doc in &docs {
		let od = out.join(doc.file_name().unwrap());
		std::fs::create_dir_all(&od).unwrap();
		let mut files: Vec<_> = std::fs::read_dir(doc).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json") && !p.ends_with("done.json")).collect();
		files.sort();
		for file in files {
			let rec = read_json(&file);
			let show = rec.get("show").and_then(Value::as_str).unwrap_or("").to_string();
			// the launch look the JS page was served with (its dev server's COZYCLAY_FIGURE)
			let look = rec.get("look").and_then(Value::as_str).unwrap_or("").to_string();
			if !stubs && look_set.as_deref() != Some(look.as_str()) {
				cc_viewport::overlays::launch(&Value::obj(vec![("figure", Value::str(look.clone()))])).unwrap();
				look_set = Some(look.clone());
			}
			let setup = parse_setup(rec.get("setup").unwrap());
			let t0 = std::time::Instant::now();
			let mut s = Studio::seeded(&setup, &parse_state(rec.get("state").unwrap(), None));
			let o = rec.get("overlay").cloned().unwrap_or(Value::Null);
			let active = o.path(&["ghosts", "active"]).cloned().unwrap_or(Value::Null);
			let mut event = vec![("active", active)];
			match show.as_str() {
				"ghosts-step" => event.push(("ghosts", Value::obj(vec![("mode", Value::str("step")), ("count", Value::Num(3.0)), ("step", Value::Num(4.0))]))),
				"ghosts-dense" => event.push(("ghosts", Value::obj(vec![("mode", Value::str("step")), ("count", Value::Num(6.0)), ("step", Value::Num(1.0))]))),
				"ghosts-keys" => event.push(("ghosts", Value::obj(vec![("mode", Value::str("keys")), ("count", Value::Num(3.0))]))),
				"physics-a" | "physics-b" => event.push(("physics", Value::obj(vec![("com", Value::Bool(true)), ("support", Value::Bool(true)), ("arc", Value::Bool(true)), ("trail", Value::Bool(true))]))),
				"draft" => {
					// the draft the JS page was given: the active character's installed take, at the JS's clock
					if let Some(d) = o.path(&["draft", "draft"]).filter(|d| !d.is_null()) {
						let id = d.get("characterId").and_then(Value::as_str).unwrap_or("");
						let rows = s.doc.path(&["scene", "stage", "characters"]).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
						let take = rows.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id)).and_then(|r| r.get("motionTake")).and_then(cc_view::scene::character_playback::compile_take_source);
						let at = d.get("at").and_then(Value::as_f64).unwrap_or(0.0);
						let frame = o.path(&["draft", "state", "frame"]).and_then(Value::as_f64).unwrap_or(0.0);
						let fps = o.path(&["motion", "fps"]).and_then(Value::as_f64).unwrap_or(24.0);
						let label = o.path(&["draft", "label", "text"]).and_then(Value::as_str).unwrap_or("").split('|').next().unwrap_or("").to_string();
						if let Some(take) = take {
							let mut draft = d.clone();
							draft.set("take", cc_view::page::overlays::take_value(&take, fps));
							draft.set("label", Value::str(label));
							event.push(("draft", draft));
							event.push(("now", Value::Num(at + (frame + 0.5) * 1000.0 / fps)));
						}
					}
				}
				_ => {}
			}
			if !stubs {
				s.overlays.apply(&Value::obj(event));
			}
			let draw = s.draw();
			let shown = cc_view::page::overlays::shown(&s, &cc_view::page::session::view_draw(&s));
			let bones = |d: &cc_view::page::view_ghosts_draw::Drawn| Value::Arr(d.bones.iter().map(|b| Value::Arr(b.iter().map(|m| Value::Arr(m.iter().map(|v| Value::Num(*v)).collect())).collect())).collect());
			let mut overlay = Vec::new();
			if let Some((entries, d)) = &shown.ghosts {
				drawn += d.records.len();
				overlay.push(("ghosts", Value::obj(vec![("entries", Value::Arr(entries.iter().map(|e| e.to_value()).collect())), ("bones", bones(d))])));
			}
			if let Some((state, d, _)) = &shown.draft {
				drawn += d.records.len();
				overlay.push(("draft", Value::obj(vec![("state", state.clone()), ("bones", bones(d))])));
			}
			if let Some((last, _, records)) = &shown.physics {
				drawn += records.len();
				overlay.push(("physics", Value::obj(vec![("drawn", last.clone())])));
			}
			ms += t0.elapsed().as_secs_f64() * 1e3;
			let name = file.file_name().unwrap().to_string_lossy().to_string();
			std::fs::write(od.join(&name), Value::obj(vec![("draw", draw), ("overlay", Value::obj(overlay))]).to_json()).unwrap();
			if let Some(r) = renderer.as_mut() {
				match cc_viewport::paint::paint_native(r, &s) {
					Ok(p) => {
						if !p.skipped.is_empty() {
							eprintln!("{}: drawn around {:?}", file.display(), p.skipped);
						}
						std::fs::write(od.join(name.replace(".json", ".png")), cc_gpu::png::encode_rgba(p.pixels.width, p.pixels.height, &p.pixels.rgba))
							.unwrap()
					}
					Err(e) => eprintln!("{}: paint failed: {e}", file.display()),
				}
			}
			shows += 1;
		}
	}
	let sign = if drawn > 0 { format!("\"sign\":\"{}\",", cc_view::page::overlays::SIGN) } else { String::new() };
	println!("{{{sign}\"shows\":{shows},\"overlayItems\":{drawn},\"ms\":{ms:.0}}}");
}
