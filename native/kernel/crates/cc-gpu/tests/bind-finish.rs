//! Lane bind-finish (crates/cc-gpu/port/bind-finish.md): the finish's own passes against the JS original's records.
//!   cd native/kernel && CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> cargo test -j 2 --release -p cc-gpu --test bind-finish -- --nocapture --test-threads 1
//! Per traced toon or plain capture (the beauty, the prepass and the quad read back by the JS): the draw list of its
//! beauty draw (from_trace) through the graph's `prepass` slot on this machine's GPU, its normals against the JS
//! prepass read-back by the picture pass line (PORT-FULL.md line 4) and its depth against the JS depth read-back
//! (share of pixels within 1e-6); then the finish quad on the JS beauty and marks with the port's prepass, against
//! the JS quad's read-back by the picture pass line. Prints `bind-finish: ...` lines and a summary.
use cc_gpu::device::{read_texture, GpuRenderer};
use cc_gpu::graph::{prepass, Frame, Resources};
use cc_gpu::measure::picture;
use cc_gpu::trace::half_to_f64;

#[test]
fn prepass_and_finish_against_the_records() {
	let Some(inputs) = cc_gpu::cases::Inputs::from_env() else {
		eprintln!("bind-finish: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let gpu = cc_gpu::Gpu::headless().expect("a GPU device");
	let mut r = GpuRenderer::new(gpu);
	let (mut cases, mut normal_pass, mut depth_pass, mut finish_pass, mut finish_same) = (0, 0, 0, 0, 0);
	let mut prepass_ms = 0.0;
	for (doc, name) in inputs.captures() {
		if !(name.starts_with("toon-") || name.starts_with("plain-")) {
			continue;
		}
		let cap = inputs.capture(&doc, &name).expect("capture");
		let (Some(beauty), Some(pre), Some(quad)) = (cap.calls.first().and_then(|c| c.read.as_ref()), cap.calls.get(1), cap.calls.iter().find(|c| !c.is_scene).and_then(|c| c.read.as_ref())) else { continue };
		let (Some(js_normal), Some(js_depth)) = (pre.read.as_ref(), pre.read_depth.as_ref()) else { continue };
		cases += 1;
		let (list, _) = cc_gpu::from_trace::draw_list(&cap).expect("draw list");
		let target = cc_gpu::frame::Target { width: js_normal.width, height: js_normal.height };
		let mut f = Frame { list: &list, target, res: Resources::default(), scene: None, normal: None, prepass_depth: None, marks: None, out: None, log: vec![] };
		let t = std::time::Instant::now();
		prepass::run(&mut r, &mut f).expect("prepass");
		let ours_normal = read_texture(&r.gpu, f.normal.as_ref().unwrap(), target.width, target.height, 4);
		prepass_ms += t.elapsed().as_secs_f64() * 1000.0;
		let ours_depth: Vec<f32> = read_texture(&r.gpu, f.prepass_depth.as_ref().unwrap(), target.width, target.height, 4).chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
		let run = &cap.run;
		let theirs_normal = js_normal.pixels.bytes(run).unwrap();
		let theirs_depth: Vec<f32> = js_depth.pixels.bytes(run).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
		let n = (target.width * target.height) as usize;
		let theirs_depth: Vec<f32> = if theirs_depth.len() == n * 4 { theirs_depth.chunks_exact(4).map(|p| p[0]).collect() } else { theirs_depth };
		let nm = picture(&ours_normal, &theirs_normal).expect("same size");
		let close = ours_depth.iter().zip(&theirs_depth).filter(|(a, b)| (**a - **b).abs() <= 1e-6).count() as f64 / n as f64;
		if nm.pass() {
			normal_pass += 1;
		}
		if close >= 0.99 {
			depth_pass += 1;
		}
		// the quad on the JS beauty and marks with the port's prepass
		let look = cc_gpu::finish::finish_look(cap.finish.as_deref().unwrap()).unwrap();
		let marks = cap.calls.iter().filter(|c| c.is_scene && c.override_kind.as_deref() == Some("LineBasicMaterial")).last().and_then(|c| c.read.as_ref()).map(|m| m.pixels.bytes(run).unwrap());
		let color: Vec<f32> = beauty.pixels.bytes(run).unwrap().chunks_exact(2).map(|b| half_to_f64(u16::from_le_bytes([b[0], b[1]])) as f32).collect();
		let camera = &cap.dump.as_ref().unwrap().camera;
		let ours = cc_gpu::finish::finish_pass(&r.gpu, &look, target.width, target.height, camera.num("near").unwrap() as f32, camera.num("far").unwrap() as f32, &color, &ours_normal, &ours_depth, marks.as_deref());
		let theirs = quad.pixels.bytes(run).unwrap();
		let fm = picture(&ours, &theirs).expect("same size");
		if fm.pass() {
			finish_pass += 1;
		}
		if ours == theirs {
			finish_same += 1;
		}
		println!("bind-finish {doc}/{name}: normals le8 {:.5} mean {:.4}; depth within 1e-6 {:.5}; finish le8 {:.5} mean {:.4} max {}", nm.le8, nm.mean, close, fm.le8, fm.mean, fm.max);
	}
	println!("bind-finish: {cases} traced captures; prepass normals pass {normal_pass}, depth pass {depth_pass}; finish on the port's prepass pass {finish_pass} ({finish_same} byte for byte); prepass {:.1} ms a frame with read-back", prepass_ms / cases.max(1) as f64);
	assert!(cases > 0, "no traced capture");
}

/// The contact occlusion (stage-occlusion.js) on the off captures: each capture's beauty list (from_trace) with the
/// pass a list carries for its document's ao (`occlusion_pass::pass`, as cc-view's finish_look puts it on with the
/// look off) through the whole graph. Counts the captures where the JS ran the pass and where the port runs it, and
/// with `CC_BIND_FINISH_OUT=<dir>` writes `<dir>/<doc>/<name>.png` for tools/oracle/picture/compare.mjs (the same
/// captures through picture-oracle, which adds no pass, are the frames without it).
#[test]
fn occlusion_on_the_off_captures() {
	let Some(inputs) = cc_gpu::cases::Inputs::from_env() else {
		eprintln!("bind-finish occlusion: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let out = std::env::var("CC_BIND_FINISH_OUT").ok().map(std::path::PathBuf::from);
	let gpu = cc_gpu::Gpu::headless().expect("a GPU device");
	let mut r = GpuRenderer::new(gpu);
	let (mut cases, mut js_ran, mut port_runs, mut agree, mut drawn) = (0, 0, 0, 0, 0);
	for (doc, name) in inputs.captures() {
		if !name.starts_with("off-") {
			continue;
		}
		let cap = inputs.capture(&doc, &name).expect("capture");
		let document = cap.document(inputs.corpus()).expect("document");
		let stage = cc_gpu::trace::active_scene(&document).and_then(|s| s.get("stage"));
		let ao = cc_gpu::lights::normalize_lighting_opt(stage.and_then(|s| s.get("lighting"))).get("ao").and_then(cc_doc::json::Value::as_f64).unwrap_or(0.0);
		let ran = cap.calls.iter().any(|c| !c.is_scene && c.material.as_ref().is_some_and(|m| m.uniform("strength").is_some()));
		let Ok((mut list, _)) = cc_gpu::from_trace::draw_list(&cap) else { continue };
		cases += 1;
		list.look.passes.extend(cc_gpu::graph::occlusion_pass::pass(ao));
		let target = cap.dump.as_ref().and_then(|d| d.target.as_ref()).map(|t| cc_gpu::frame::Target { width: t.num("width").unwrap_or(1920.0) as u32, height: t.num("height").unwrap_or(1080.0) as u32 }).unwrap_or(cc_gpu::frame::Target { width: 1920, height: 1080 });
		let (tex, log) = cc_gpu::graph::color_texture(&mut r, &list, target).expect("drawn");
		let runs = log.iter().any(|(n, l)| *n == "occlusion" && l.starts_with("strength"));
		js_ran += ran as u32;
		port_runs += runs as u32;
		agree += (ran == runs) as u32;
		if let Some(dir) = &out {
			let mut rgba = read_texture(&r.gpu, &tex, target.width, target.height, 4);
			cc_gpu::measure::flip_rows(&mut rgba, target.width, target.height);
			let mut pixels = cc_gpu::frame::Pixels { width: target.width, height: target.height, rgba };
			cc_gpu::graph::overlays::compose(&mut pixels, &list);
			std::fs::create_dir_all(dir.join(&doc)).unwrap();
			std::fs::write(dir.join(&doc).join(format!("{name}.png")), cc_gpu::png::encode_rgba(pixels.width, pixels.height, &pixels.rgba)).unwrap();
			drawn += 1;
		}
		println!("bind-finish occlusion {doc}/{name}: ao {ao}; JS ran {ran}, port runs {runs}");
	}
	println!("bind-finish occlusion: {cases} off captures; the JS ran the pass in {js_ran}, the port in {port_runs}, the same decision in {agree}; {drawn} written");
	assert!(cases > 0, "no off capture");
}
