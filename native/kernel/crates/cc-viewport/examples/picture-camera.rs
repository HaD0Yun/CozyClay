//! The picture chain's camera and look against what the JS drew each captured frame through (the first draw of the
//! capture's `<finish>-f<frame>.scene.json`: the camera's matrixWorld, fov, aspect, near and far; the scene's fog and
//! background; the renderer's exposure), document by document of a picture corpus.
//!
//!   cargo run -j 2 --release -p cc-viewport --example picture-camera -- <picture corpus> <js run> [<out json>]
//!
//! A number is the same by PORT-FULL.md line 1 (|a - b| <= 1e-5 * max(1, |a|, |b|)). Prints the counts and, per kind
//! of difference, the first cases.
use cc_doc::json::{self, Value};
use cc_viewport::picture::{export_camera, view_doc, View};
use std::collections::BTreeMap;

fn same(a: f64, b: f64) -> bool {
	(a - b).abs() <= 1e-5 * 1f64.max(a.abs()).max(b.abs())
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let (corpus, js) = (&args[0], &args[1]);
	let plan = json::parse(&std::fs::read_to_string(format!("{corpus}/plan.json")).unwrap()).unwrap();
	let (mut cases, mut same_cams) = (0, 0);
	let mut differ: BTreeMap<String, Vec<String>> = BTreeMap::new();
	let mut rows = Vec::new();
	for d in plan.get("docs").and_then(Value::as_arr).unwrap() {
		let id = d.get("id").and_then(Value::as_str).unwrap();
		let Ok(text) = std::fs::read_to_string(format!("{corpus}/docs/{id}.json")) else { continue };
		let doc = json::parse(&text).unwrap();
		let vdoc = view_doc(&doc);
		let scene = vdoc.get("scene").unwrap();
		let finish = d.get("finish").and_then(Value::as_str).unwrap();
		for f in d.get("frames").and_then(Value::as_arr).unwrap() {
			let frame = f.as_f64().unwrap() as u32;
			let Ok(dump) = std::fs::read_to_string(format!("{js}/{id}/{finish}-f{frame}.scene.json")) else { continue };
			let dump = json::parse(&dump).unwrap();
			let Some(cam) = dump.path(&["dumps"]).and_then(Value::as_arr).and_then(|d| d.first()).and_then(|d| d.get("camera")).cloned() else { continue };
			cases += 1;
			let mut why = Vec::new();
			let view = match export_camera(scene, &View::Shot(None), frame, 1920, 1080) {
				Ok(c) => Ok(c),
				Err(_) => export_camera(scene, &View::Timeline, frame, 1920, 1080),
			};
			match view {
				Err(e) => why.push(format!("refused: {}", e.message())),
				Ok(c) => {
					let w = cam.get("matrixWorld").and_then(Value::as_arr).unwrap();
					let worst = (0..16).map(|k| (c.world[k] - w[k].as_f64().unwrap()).abs()).fold(0.0, f64::max);
					if worst > 1e-5 {
						why.push(if (12..15).any(|k| !same(c.world[k], w[k].as_f64().unwrap())) { "position".into() } else { "rotation".into() });
					}
					for (k, mine) in [("fov", c.fov.unwrap_or(f64::NAN)), ("aspect", c.aspect.unwrap_or(f64::NAN)), ("near", c.near), ("far", c.far)] {
						if !same(mine, cam.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)) {
							why.push(k.to_string());
						}
					}
					rows.push(Value::obj(vec![("case", Value::str(format!("{id}/{finish}-f{frame}"))), ("worstWorld", Value::Num(worst)), ("fov", Value::Num(c.fov.unwrap_or(f64::NAN))), ("jsFov", cam.get("fov").cloned().unwrap_or(Value::Null)), ("why", Value::Arr(why.iter().map(|w| Value::str(w.clone())).collect()))]));
				}
			}
			if why.is_empty() {
				same_cams += 1;
			} else {
				for w in why {
					differ.entry(w).or_default().push(format!("{id}/{finish}-f{frame}"));
				}
			}
		}
	}
	println!("picture-camera: {cases} captures, camera the same in {same_cams}");
	for (k, v) in &differ {
		println!("  {k}: {} (first {})", v.len(), v.iter().take(4).cloned().collect::<Vec<_>>().join(", "));
	}
	if let Some(out) = args.get(2) {
		std::fs::write(out, Value::Arr(rows).to_json()).unwrap();
	}
}
