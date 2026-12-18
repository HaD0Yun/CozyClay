//! The physics view (physics_view.rs) on every character take of every document in a folder, every frame: comAt,
//! supportAt, tipTrails and airArcs, written as one JSON object keyed `<file>|<scene index>|<character id>` for a comparison
//! with the JS original's numbers on the same documents.
//!
//!   cargo run -j 2 --release -p cc-viewport --example physics-all -- <docs dir> <out.json>
use cc_doc::json::Value;

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let mut names: Vec<_> = std::fs::read_dir(&args[0]).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).collect();
	names.sort();
	let n = Value::Num;
	let v3 = |p: &[f64; 3]| Value::Arr(p.iter().map(|x| n(*x)).collect());
	let mut out = Vec::new();
	let t0 = std::time::Instant::now();
	for path in &names {
		let doc = cc_doc::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let file = path.file_name().unwrap().to_string_lossy().to_string();
		let scenes = doc.get("scenes").and_then(|s| s.get("scenes")).and_then(Value::as_arr).unwrap_or(&[]);
		for (si, s) in scenes.iter().enumerate() {
			let objects: Vec<Value> = s.get("objects").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
			for ch in s.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]) {
				let Some(source) = ch.get("motionTake").filter(|v| !v.is_null()) else { continue };
				let key = format!("{file}|{si}|{}", ch.get("id").and_then(Value::as_str).unwrap_or(""));
				let Some(take) = cc_view::scene::character_playback::compile_take_source(source) else {
					out.push((key, Value::obj(vec![("error", Value::str("compile"))])));
					continue;
				};
				let fps = source.path(&["spec", "fps"]).and_then(Value::as_f64).unwrap_or(24.0);
				let Some(view) = cc_viewport::physics_view::physics_view(&take, source, &objects, fps) else {
					out.push((key, Value::obj(vec![("view", Value::Null)])));
					continue;
				};
				let frames = (0..take.frame_count)
					.map(|f| {
						let (ff, p, ground, state, margin) = view.com_at(f as f64);
						let com = Value::obj(vec![("frame", n(ff as f64)), ("p", v3(&p)), ("ground", n(ground)), ("state", Value::str(state)), ("margin", margin.map_or(Value::Null, n))]);
						let trails = view.tip_trails(f as f64).into_iter().map(|(id, points)| Value::obj(vec![("id", Value::str(id)), ("points", Value::Arr(points.iter().map(v3).collect()))])).collect();
						Value::obj(vec![("com", com), ("support", Value::Arr(view.support_at(f as f64).iter().map(v3).collect())), ("trails", Value::Arr(trails))])
					})
					.collect();
				let arcs = view
					.arcs
					.iter()
					.map(|a| Value::obj(vec![("a", n(a.a as f64)), ("b", n(a.b as f64)), ("float", Value::Bool(a.float)), ("path", Value::Arr(a.path.iter().map(v3).collect())), ("fit", Value::Arr(a.fit.iter().map(v3).collect())), ("worst", n(a.worst))]))
					.collect();
				out.push((key, Value::obj(vec![("n", n(take.frame_count as f64)), ("frames", Value::Arr(frames)), ("arcs", Value::Arr(arcs))])));
			}
		}
	}
	let ms = t0.elapsed().as_millis();
	let takes = out.len();
	let obj = Value::Obj(out.into_iter().collect());
	std::fs::write(&args[1], obj.to_json()).unwrap();
	println!("{{\"takes\":{takes},\"ms\":{ms}}}");
}
