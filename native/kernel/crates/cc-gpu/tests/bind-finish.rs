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

/// The finish in the real chain (lane dev-finish): per traced toon or plain capture whose real-chain picture was drawn
/// with `CC_FINISH_DUMP` (the toon pass's inputs and output, moved to `<dumps>/<doc>/<name>/`), each input against
/// the JS's read-back of the same call (beauty: call 0; normals and depth: the normal prepass; marks: the line call)
/// and the output against the JS quad; then the quad again with one input taken from the JS, so the output's
/// difference is split by input.
///   CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> CC_FINISH_DUMPS=<dumps> cargo test -j 2 --release -p cc-gpu --test bind-finish -- real_chain --nocapture
#[test]
fn real_chain_inputs_against_the_records() {
	let (Some(inputs), Some(dumps)) = (cc_gpu::cases::Inputs::from_env(), std::env::var_os("CC_FINISH_DUMPS").map(std::path::PathBuf::from)) else {
		eprintln!("bind-finish real chain: skipped (CC_PICTURE_CORPUS, CC_PICTURE_JS and CC_FINISH_DUMPS are not all set)");
		return;
	};
	let mut r = GpuRenderer::new(cc_gpu::Gpu::headless().expect("a GPU device"));
	let (mut cases, mut trace_sum, mut out_pass, mut js_beauty_pass) = (0, 0f64, 0, 0);
	let mut extra = [0u32; 3];
	let mut sums = [0f64; 8];
	for (doc, name) in inputs.captures() {
		let dir = dumps.join(&doc).join(&name);
		let Ok(info) = std::fs::read_to_string(dir.join("info.json")) else { continue };
		let cap = inputs.capture(&doc, &name).expect("capture");
		let (Some(beauty), Some(pre), Some(quad)) = (cap.calls.first().and_then(|c| c.read.as_ref()), cap.calls.get(1), cap.calls.iter().find(|c| !c.is_scene).and_then(|c| c.read.as_ref())) else {
			println!("bind-finish real chain {doc}/{name}: the JS run read back no beauty, prepass or quad");
			continue;
		};
		let Some(js_normal) = pre.read.as_ref() else {
			println!("bind-finish real chain {doc}/{name}: the JS run read back no prepass");
			continue;
		};
		let info = cc_doc::json::parse(&info).expect("info");
		let num = |k: &str| info.get(k).and_then(cc_doc::json::Value::as_f64).unwrap();
		let (w, h, near, far) = (num("width") as u32, num("height") as u32, num("near") as f32, num("far") as f32);
		if (w, h) != (quad.width, quad.height) {
			println!("bind-finish real chain {doc}/{name}: size {w} x {h} against {} x {}", quad.width, quad.height);
			continue;
		}
		cases += 1;
		let run = &cap.run;
		let n = (w * h) as usize;
		let read = |f: &str| std::fs::read(dir.join(f)).ok();
		let our_beauty = read("beauty.rgba").expect("beauty");
		let our_normal = read("normal.rgba").expect("normal");
		let our_depth: Vec<f32> = read("depth.r32").expect("depth").chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
		let our_marks = read("marks.rgba");
		let our_out = read("out.rgba").expect("out");
		let js_color: Vec<f32> = beauty.pixels.bytes(run).unwrap().chunks_exact(2).map(|b| half_to_f64(u16::from_le_bytes([b[0], b[1]])) as f32).collect();
		let js_beauty8: Vec<u8> = js_color.iter().map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8).collect();
		let our_color: Vec<f32> = our_beauty.iter().map(|b| *b as f32 / 255.0).collect();
		let js_n = js_normal.pixels.bytes(run).unwrap();
		// the JS depth where the run read it back (the Mac run did; the box run did not): else ours stands in
		let js_d: Vec<f32> = match pre.read_depth.as_ref() {
			Some(d) => d.pixels.bytes(run).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect(),
			None => our_depth.clone(),
		};
		let js_d: Vec<f32> = if js_d.len() == n * 4 { js_d.chunks_exact(4).map(|p| p[0]).collect() } else { js_d };
		let js_marks = cap.calls.iter().filter(|c| c.is_scene && c.override_kind.as_deref() == Some("LineBasicMaterial")).last().and_then(|c| c.read.as_ref()).map(|m| m.pixels.bytes(run).unwrap());
		let theirs = quad.pixels.bytes(run).unwrap();
		let look = cc_gpu::finish::finish_look(cap.finish.as_deref().unwrap()).unwrap();
		// the JS's own beauty draw (from_trace) through the device: what the device alone does with the JS's list
		let (trace_beauty, trace_normal) = cc_gpu::from_trace::draw_list(&cap).ok().and_then(|(list, _)| {
			let f = cc_gpu::graph::draw(&mut r, &list, cc_gpu::frame::Target { width: w, height: h }).ok()?;
			Some((f.scene.as_ref().map(|s| read_texture(&r.gpu, &s.color, w, h, 4)), f.normal.as_ref().map(|t| read_texture(&r.gpu, t, w, h, 4))))
		}).unwrap_or((None, None));
		let off8 = |a: &[u8], b: &[u8]| a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| (0..4).any(|i| p[i].abs_diff(q[i]) > 8)).count();
		let mt = trace_beauty.as_ref().and_then(|t| picture(t, &js_beauty8));
		trace_sum += mt.as_ref().map(|m| m.mean).unwrap_or(0.0);
		let quad_on = |c: &[f32], nn: &[u8], d: &[f32], m: Option<&[u8]>| picture(&cc_gpu::finish::finish_pass(&r.gpu, &look, w, h, near, far, c, nn, d, m), &theirs).unwrap();
		let mb = picture(&our_beauty, &js_beauty8).unwrap();
		let mn = picture(&our_normal, &js_n).unwrap();
		let depth_close = our_depth.iter().zip(&js_d).filter(|(a, b)| (**a - **b).abs() <= 1e-6).count() as f64 / n as f64;
		let mo = picture(&our_out, &theirs).unwrap();
		let all_ours = quad_on(&our_color, &our_normal, &our_depth, our_marks.as_deref());
		let js_beauty_in = quad_on(&js_color, &our_normal, &our_depth, our_marks.as_deref());
		let js_prepass_in = quad_on(&our_color, &js_n, &js_d, our_marks.as_deref());
		let js_marks_in = quad_on(&our_color, &our_normal, &our_depth, js_marks.as_deref());
		if let Some(dir) = std::env::var_os("CC_FINISH_SHEETS").map(std::path::PathBuf::from) {
			let _ = std::fs::create_dir_all(&dir);
			let png = cc_gpu::png::encode_rgba(w, h, &half_sheet(&[&js_beauty8, &our_beauty, trace_beauty.as_deref().unwrap_or(&theirs), &our_out], w, h));
			let _ = std::fs::write(dir.join(format!("{doc}-{name}.png")), png);
		}
		// the quad on the JS beauty: with the JS prepass (ours: the marks), with the JS prepass and marks (the module check)
		let js_bp = quad_on(&js_color, &js_n, &js_d, our_marks.as_deref());
		let js_bpm = quad_on(&js_color, &js_n, &js_d, js_marks.as_deref());
		let js_bm = quad_on(&js_color, &our_normal, &our_depth, js_marks.as_deref());
		extra[0] += js_bp.pass() as u32;
		extra[1] += js_bpm.pass() as u32;
		extra[2] += js_bm.pass() as u32;
		println!("bind-finish real chain {doc}/{name}: on the JS beauty: ours {:.3}{}, JS prepass {:.3}{}, JS marks {:.3}{}, JS prepass and marks {:.3}{}", js_beauty_in.mean, if js_beauty_in.pass() { " pass" } else { "" }, js_bp.mean, if js_bp.pass() { " pass" } else { "" }, js_bm.mean, if js_bm.pass() { " pass" } else { "" }, js_bpm.mean, if js_bpm.pass() { " pass" } else { "" });
		println!("bind-finish real chain {doc}/{name}: normal pixels off by more than 8: real chain {}, the JS list's prepass {}", off8(&our_normal, &js_n), trace_normal.as_ref().map(|t| off8(t, &js_n) as i64).unwrap_or(-1));
		if let (Some(a), Some(b)) = (our_marks.as_ref(), js_marks.as_ref()) {
			// the finish reads the marks' red channel only
			let red_off = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p[0].abs_diff(q[0]) > 8).count();
			println!("bind-finish real chain {doc}/{name}: mark pixels (red) off by more than 8: {red_off} (ours lit {}, JS lit {})", a.chunks_exact(4).filter(|p| p[0] > 8).count(), b.chunks_exact(4).filter(|p| p[0] > 8).count());
			if std::env::var_os("CC_FINISH_NORMAL_SHEETS").is_some() {
				if let Some(dir) = std::env::var_os("CC_FINISH_SHEETS").map(std::path::PathBuf::from) {
					let png = cc_gpu::png::encode_rgba(w, h, &half_sheet(&[b, a, &js_beauty8, &our_beauty], w, h));
					let _ = std::fs::write(dir.join(format!("{doc}-{name}-marks.png")), png);
				}
			}
		}
		out_pass += mo.pass() as u32;
		js_beauty_pass += js_beauty_in.pass() as u32;
		if std::env::var_os("CC_FINISH_NORMAL_SHEETS").is_some() {
			if let Some(dir) = std::env::var_os("CC_FINISH_SHEETS").map(std::path::PathBuf::from) {
				// bottom right: where the normals differ beyond 8 (white), on the JS beauty darkened
				let mask: Vec<u8> = js_n.chunks_exact(4).zip(our_normal.chunks_exact(4)).zip(js_beauty8.chunks_exact(4)).flat_map(|((a, b), c)| if (0..4).any(|i| a[i].abs_diff(b[i]) > 8) { [255, 255, 255, 255] } else { [c[0] / 3, c[1] / 3, c[2] / 3, 255] }).collect();
				let png = cc_gpu::png::encode_rgba(w, h, &half_sheet(&[&js_n, &our_normal, &js_beauty8, &mask], w, h));
				let _ = std::fs::write(dir.join(format!("{doc}-{name}-normal.png")), png);
			}
		}
		for (i, v) in [mb.mean, mn.mean, depth_close, mo.mean, all_ours.mean, js_beauty_in.mean, js_prepass_in.mean, js_marks_in.mean].iter().enumerate() {
			sums[i] += v;
		}
		println!(
			"bind-finish real chain {doc}/{name}: beauty mean {:.3} le8 {:.4} (the JS list through the device {:.3}); normals mean {:.3} le8 {:.4}; depth within 1e-6 {:.4}; marks ours {} js {}; out mean {:.3} le8 {:.4} | quad on ours {:.3}, JS beauty {:.3}, JS prepass {:.3}, JS marks {:.3}",
			mb.mean, mb.le8, mt.map(|m| m.mean).unwrap_or(f64::NAN), mn.mean, mn.le8, depth_close, our_marks.is_some(), js_marks.is_some(), mo.mean, mo.le8, all_ours.mean, js_beauty_in.mean, js_prepass_in.mean, js_marks_in.mean
		);
	}
	let m = |i: usize| sums[i] / cases.max(1) as f64;
	println!("bind-finish real chain: out passes line 4 in {out_pass} of {cases}; the quad on the JS beauty with the rest ours passes in {js_beauty_pass}, with the JS prepass {}, with the JS marks {}, with both {}", extra[0], extra[2], extra[1]);
	println!("bind-finish real chain: {cases} captures; means: beauty {:.3} (the JS list through the device {:.3}), normals {:.3}, depth close {:.4}, out {:.3}; quad on ours {:.3}, with JS beauty {:.3}, with JS prepass {:.3}, with JS marks {:.3}", m(0), trace_sum / cases.max(1) as f64, m(1), m(2), m(3), m(4), m(5), m(6), m(7));
}

/// Four RGBA8 pictures of `w` x `h` in GL rows as one sheet of half size, two by two, rows top first (alpha opaque).
fn half_sheet(p: &[&[u8]; 4], w: u32, h: u32) -> Vec<u8> {
	let (hw, hh) = (w / 2, h / 2);
	let mut out = vec![255u8; (w * h * 4) as usize];
	for (k, pic) in p.iter().enumerate() {
		let (ox, oy) = ((k as u32 % 2) * hw, (k as u32 / 2) * hh);
		for y in 0..hh {
			for x in 0..hw {
				let src = (((h - 1 - y * 2) * w + x * 2) * 4) as usize;
				let dst = (((oy + y) * w + ox + x) * 4) as usize;
				out[dst..dst + 3].copy_from_slice(&pic[src..src + 3]);
			}
		}
	}
	out
}
