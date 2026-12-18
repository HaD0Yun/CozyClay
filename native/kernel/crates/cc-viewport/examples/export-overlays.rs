//! The physics overlay in a page export (lane dv-other): every physics show recorded by
//! tools/oracle/bind/overlays-record.mjs (`<dir>/<doc>/physics-*.json`) opened in the viewport session with the
//! overlay turned on as the page's bind slot turns it on, and the same document's export list at the session's frame
//! (`export::export_list`, the page's exports and captures) with the page's overlay settings handed over as
//! src/kernel/bind/export.js hands them (`export_overlays`). Same when the export's overlay items are the session's
//! physics overlay items one for one: mesh, matrix, materials, order, depth test (the overlay the JS export path
//! poses for the recorded frame is the one the viewport poses for the playhead at that frame); and the export's other
//! items are those of the export with the overlay off.
//!
//!   cargo run -j 2 --release -p cc-viewport --example export-overlays -- <shows dir> [--off]
//! `--off`: the page never hands its settings over (the base): the export draws no overlay.
use cc_doc::json::Value;
use cc_view::oracle::{parse_setup, parse_state, read_json};
use cc_view::page::session::Studio;
use cc_viewport::export::{export_list, page_overlays_of, set_page_overlays};
use cc_viewport::picture::{Picture, View};

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let dir = std::path::Path::new(&args[0]);
	let off = args.iter().any(|a| a == "--off");
	cc_viewport::list::bind();
	cc_viewport::overlays::bind();
	let mut docs: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("done.json").exists()).collect();
	docs.sort();
	let (mut shows, mut same, mut items, mut ms) = (0, 0, 0usize, 0.0);
	let mut differ: Vec<String> = Vec::new();
	for doc in &docs {
		let mut files: Vec<_> = std::fs::read_dir(doc).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("physics-")) && p.extension().is_some_and(|x| x == "json")).collect();
		files.sort();
		for file in files {
			let rec = read_json(&file);
			if rec.get("look").and_then(Value::as_str).is_some_and(|l| !l.is_empty()) {
				continue;
			}
			let setup = parse_setup(rec.get("setup").unwrap());
			let mut s = Studio::seeded(&setup, &parse_state(rec.get("state").unwrap(), None));
			let active = rec.path(&["overlay", "ghosts", "active"]).cloned().unwrap_or(Value::Null);
			let physics = Value::obj(vec![("com", Value::Bool(true)), ("support", Value::Bool(true)), ("arc", Value::Bool(true)), ("trail", Value::Bool(true))]);
			s.overlays.apply(&Value::obj(vec![("active", active.clone()), ("physics", physics.clone())]));
			let shown = cc_view::page::overlays::shown(&s, &cc_view::page::session::view_draw(&s));
			let want = shown.physics.map(|(_, f, _)| f).unwrap_or_default();
			// the page's document as the project file holds it (the session holds its active scene)
			let project = Value::obj(vec![("scenes", Value::obj(vec![("activeSceneId", s.doc.get("activeSceneId").cloned().unwrap_or(Value::Null)), ("scenes", Value::Arr(vec![s.doc.get("scene").cloned().unwrap_or(Value::Null)]))]))]);
			let picture = Picture { frame: s.frame, view: View::Timeline, width: 640, height: 360, toon: true };
			set_page_overlays(None);
			let plain = export_list(&project, &picture).map(|(l, _, _)| l);
			let t0 = std::time::Instant::now();
			set_page_overlays((!off).then(|| page_overlays_of(&Value::obj(vec![("physics", physics.clone()), ("active", active.clone())]))));
			let with = export_list(&project, &picture);
			ms += t0.elapsed().as_secs_f64() * 1e3;
			set_page_overlays(None);
			let name = format!("{}/{}", doc.file_name().unwrap().to_string_lossy(), file.file_name().unwrap().to_string_lossy());
			shows += 1;
			let (Ok(plain), Ok((list, report, _))) = (plain, with) else {
				differ.push(format!("{name}: export refused"));
				continue;
			};
			let n = report.physics_overlay;
			items += n;
			let base = list.items.len() - n;
			let why = if n != want.items.len() {
				Some(format!("overlay items {n}, the session's {}", want.items.len()))
			} else if base != plain.items.len() {
				Some(format!("scene items {base}, without the overlay {}", plain.items.len()))
			} else {
				want.items.iter().zip(&list.items[base..]).enumerate().find_map(|(k, (a, b))| {
					let mesh = |l: &[cc_gpu::frame::Mesh], id: cc_gpu::frame::MeshId| format!("{:?}", l[id.0 as usize]);
					let mats = |l: &[cc_gpu::frame::Material], ids: &[cc_gpu::frame::MaterialId]| ids.iter().map(|m| format!("{:?}", l[m.0 as usize])).collect::<Vec<_>>();
					let differs = a.transform != b.transform
						|| mesh(&want.meshes, a.mesh) != mesh(&list.meshes, b.mesh)
						|| mats(&want.materials, &a.materials) != mats(&list.materials, &b.materials)
						|| a.render_order != b.render_order
						|| b.layer != cc_gpu::frame::Layer::Both;
					differs.then(|| format!("overlay item {k}"))
				})
			};
			match why {
				None => same += 1,
				Some(w) => differ.push(format!("{name}: {w}")),
			}
		}
	}
	for d in differ.iter().take(10) {
		eprintln!("{d}");
	}
	let sign = if items > 0 { "\"sign\":\"export-physics-overlay\"," } else { "" };
	println!("{{{sign}\"shows\":{shows},\"same\":{same},\"different\":{},\"overlayItems\":{items},\"ms\":{ms:.0}}}", differ.len());
}
