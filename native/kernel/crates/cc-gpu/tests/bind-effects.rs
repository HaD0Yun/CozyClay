//! Lane bind-effects (port/bind-effects.md): the effect meshes drawn by the device and the pass graph.
//!
//! frames: every capture of the documents named in `CC_EFFECTS_DOCS` (one id a line; all captures when unset) drawn
//! from its dump (from_trace, then `effect_meshes::bind_trace`) through the pass graph, written as
//! `<CC_EFFECTS_OUT>/<doc>/<name>.png` for tools/oracle/picture/compare.mjs. Run once with the passes on and once
//! with `CC_GPU_PASSES_OFF=effects`. `CC_EFFECTS_NO_FINISH=1` draws the toon captures without their finish passes
//! (bind-finish's), for the sheets only.
//!   CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> CC_EFFECTS_OUT=<dir> [CC_EFFECTS_DOCS=<file>] \
//!     cargo test -j 2 --release -p cc-gpu --test bind-effects -- frames --nocapture
//! document_path: the same captures' colour frames with the effects made from the document (`document_effects`, as
//! the video's list makes them) in place of the dump's instance data, against the dump-bound frames (mean d).
//! video_range: one effect document's frame range through `Renderer::render_range` with the effects of every frame
//! made from the document, and the frames the JS run holds compared with it.
use cc_gpu::cases::Inputs;
use cc_gpu::device::GpuRenderer;
use cc_gpu::effect_meshes;
use cc_gpu::effects::Take;
use cc_gpu::frame::*;
use cc_gpu::trace::Capture;
use cc_gpu::Gpu;
use cc_doc::json::Value;
use std::path::PathBuf;

fn docs_filter() -> Option<Vec<String>> {
	let p = std::env::var("CC_EFFECTS_DOCS").ok()?;
	Some(std::fs::read_to_string(p).ok()?.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
}

fn target_of(cap: &Capture) -> Target {
	cap.dump.as_ref().and_then(|d| d.target.as_ref()).map(|t| Target { width: t.num("width").unwrap_or(1920.0) as u32, height: t.num("height").unwrap_or(1080.0) as u32 }).unwrap_or(Target { width: 1920, height: 1080 })
}

/// The colour picture through the graph, read back and flipped, overlays laid on (graph::render_color), with the
/// graph's log.
fn color(r: &mut GpuRenderer, list: &DrawList, target: Target) -> Result<(Pixels, Vec<(&'static str, String)>), GpuError> {
	let (tex, log) = cc_gpu::graph::color_texture(r, list, target)?;
	let mut rgba = cc_gpu::device::read_texture(&r.gpu, &tex, target.width, target.height, 4);
	cc_gpu::measure::flip_rows(&mut rgba, target.width, target.height);
	let mut pixels = Pixels { width: target.width, height: target.height, rgba };
	cc_gpu::graph::overlays::compose(&mut pixels, list);
	Ok((pixels, log))
}

/// A capture's list with its effect meshes bound.
fn bound_list(cap: &Capture) -> Result<(DrawList, usize), String> {
	let (mut list, mut extra) = cc_gpu::from_trace::draw_list(cap)?;
	let n = effect_meshes::bind_trace(cap, &mut list, &mut extra);
	Ok((list, n))
}

/// The transparent entries three lists after the first effect mesh that are not effect meshes: what the effects pass,
/// drawn after the whole scene, draws in another order than three.
fn after_effects(list: &DrawList) -> usize {
	let lists = cc_gpu::order::lists(list, list.layer);
	let is_fx = |m: usize| matches!(&list.materials[m], Material::Program { program, .. } if program == "effects/particles" || program == "effects/ribbons");
	match lists.transparent.iter().position(|e| is_fx(e.material)) {
		Some(i) => lists.transparent[i..].iter().filter(|e| !is_fx(e.material)).count(),
		None => 0,
	}
}

#[test]
fn frames() {
	let (Some(inputs), Ok(out)) = (Inputs::from_env(), std::env::var("CC_EFFECTS_OUT")) else {
		eprintln!("frames: skipped (CC_PICTURE_CORPUS, CC_PICTURE_JS and CC_EFFECTS_OUT are not all set)");
		return;
	};
	let out = PathBuf::from(out);
	let only = docs_filter();
	let gpu = Gpu::headless().expect("a GPU device");
	let mut r = GpuRenderer::new(gpu);
	let (mut drawn, mut failed, mut effect_frames) = (0, 0, 0);
	let t = std::time::Instant::now();
	for (doc, name) in inputs.captures() {
		if only.as_ref().is_some_and(|o| !o.contains(&doc)) {
			continue;
		}
		let result = (|| -> Result<String, String> {
			let cap = inputs.capture(&doc, &name)?;
			let (mut list, bound) = bound_list(&cap)?;
			// CC_EFFECTS_NO_FINISH: the finish's screen passes (bind-finish's) left out, for sheets of the effects alone
			if std::env::var("CC_EFFECTS_NO_FINISH").is_ok() {
				list.look.passes.clear();
			}
			// CC_EFFECTS_NO_HALO: the glow halos (additive sprites, object-glow.js makeHalo) left out, to measure what
			// they change against the JS (the pixels on and off differ)
			if std::env::var("CC_EFFECTS_NO_HALO").is_ok() {
				let halo: Vec<bool> = list.materials.iter().map(|m| matches!(m, Material::Sprite { base, .. } if base.blend == Blend::Additive)).collect();
				list.items.retain(|it| !it.materials.iter().any(|m| halo.get(m.0 as usize).copied().unwrap_or(false)));
			}
			let target = target_of(&cap);
			let (pixels, note) = match cap.pass.as_deref() {
				Some("depth") => {
					let own = list.materials.iter().filter(|m| matches!(m, Material::Program { program, uniforms, .. } if program.starts_with("effects/") && cc_gpu::graph::effect_programs::ufloat(uniforms, "passDepth", 0.0) > 0.5)).count();
					(r.render(&list, target, Output::Depth).map_err(|e| e.0)?, format!("own depth of {own} effect meshes"))
				}
				Some("normal") => (r.render(&list, target, Output::Normal).map_err(|e| e.0)?, String::new()),
				_ => {
					let (p, log) = color(&mut r, &list, target).map_err(|e| e.0)?;
					(p, log.iter().find(|(n, _)| *n == "effects").map(|(_, t)| t.clone()).unwrap_or_default())
				}
			};
			std::fs::create_dir_all(out.join(&doc)).map_err(|e| e.to_string())?;
			std::fs::write(out.join(&doc).join(format!("{name}.png")), cc_gpu::png::encode_rgba(pixels.width, pixels.height, &pixels.rgba)).map_err(|e| e.to_string())?;
			if bound > 0 {
				effect_frames += 1;
			}
			let skipped = if r.skipped.is_empty() { String::new() } else { format!("; skipped {:?}", r.skipped) };
			Ok(format!("{bound} effect nodes bound; {note}; {} transparent items three draws after an effect mesh{skipped}", after_effects(&list)))
		})();
		match result {
			Ok(note) => {
				drawn += 1;
				println!("{doc}/{name} drawn: {note}");
			}
			Err(why) => {
				failed += 1;
				println!("{doc}/{name} not drawn: {why}");
			}
		}
	}
	println!("frames: {drawn} drawn ({effect_frames} with effect meshes), {failed} not, {:.1} s", t.elapsed().as_secs_f64());
	assert!(drawn > 0, "no capture was drawn");
}

/// The Studio's take of a document as the effect_meshes check reads it (the plan's frame count, 24 fps, the cast's
/// object tracks).
fn take_of(inputs: &Inputs, doc_id: &str, doc: &Value) -> Take {
	let plan = std::fs::read_to_string(inputs.corpus().join("plan.json")).ok().and_then(|t| cc_doc::json::parse(&t).ok());
	let frame_count = plan.as_ref().and_then(|p| p.get("docs")).and_then(Value::as_arr).and_then(|d| d.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(doc_id))).and_then(|x| x.get("frameCount")).and_then(Value::as_f64).unwrap_or(f64::NAN);
	Take { frame_count, fps: 24.0, tracks: Some(effect_meshes::object_tracks_of(doc)) }
}

/// `list` (from a capture) with its dump's effect nodes taken out and the document's effects at `frame` put in.
fn document_list(cap: &Capture, objects: &[Value], take: Take, frame: f64, own: Option<cc_gpu::passes::DepthRamp>) -> Result<DrawList, String> {
	let (mut list, extra) = cc_gpu::from_trace::draw_list(cap)?;
	let dump = cap.dump.as_ref().ok_or("no dump")?;
	let effect_nodes: Vec<u32> = dump.nodes.iter().filter(|n| n.geometry.as_deref().and_then(|g| cap.geometry(g)).is_some_and(|g| g.attribute("iPos").is_some() || g.attribute("rA0").is_some())).map(|n| n.id).collect();
	let keep: Vec<bool> = extra.item_nodes.iter().map(|n| !effect_nodes.contains(n)).collect();
	let mut k = keep.iter();
	list.items.retain(|_| *k.next().unwrap());
	let opacity = 1.0;
	effect_meshes::add_to(&mut list, effect_meshes::document_effects(objects, take, frame, opacity, own));
	Ok(list)
}

fn mean_d(a: &Pixels, b: &Pixels) -> f64 {
	let n = (a.width * a.height) as usize;
	let mut sum = 0u64;
	for i in 0..n {
		let s = i * 4;
		sum += (0..4).map(|c| a.rgba[s + c].abs_diff(b.rgba[s + c])).max().unwrap() as u64;
	}
	sum as f64 / n as f64
}

#[test]
fn document_path() {
	let Some(inputs) = Inputs::from_env() else {
		eprintln!("document_path: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let only = docs_filter();
	let gpu = Gpu::headless().expect("a GPU device");
	let mut r = GpuRenderer::new(gpu);
	let (mut cases, mut same) = (0, 0);
	for (doc, name) in inputs.captures() {
		if only.as_ref().is_some_and(|o| !o.contains(&doc)) || name.starts_with("pass-normal") {
			continue;
		}
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Ok((mut list, bound)) = bound_list(&cap) else { continue };
		if bound == 0 {
			continue;
		}
		// the finish's screen passes are bind-finish's: both sides are drawn without them (the effects are drawn before them)
		let finish = !list.look.passes.is_empty();
		list.look.passes.clear();
		let Ok(document) = cap.document(inputs.corpus()) else { continue };
		let objects = cc_gpu::effects::scene_objects(&document).0;
		let target = target_of(&cap);
		let depth = cap.pass.as_deref() == Some("depth");
		let own = depth.then(|| {
			let near = match list.camera.projection {
				Projection::Perspective { near, .. } | Projection::Orthographic { near, .. } => near as f64,
			};
			cc_gpu::passes::depth_ramp(Some(near), None, "ratio")
		});
		let Ok(mut dl) = document_list(&cap, &objects, take_of(&inputs, &doc, &document), cap.frame as f64, own) else { continue };
		dl.look.passes.clear();
		let draw = |r: &mut GpuRenderer, l: &DrawList| if depth { r.render(l, target, Output::Depth).map_err(|e| e.0) } else { color(r, l, target).map(|x| x.0).map_err(|e| e.0) };
		let (Ok(a), Ok(b)) = (draw(&mut r, &list), draw(&mut r, &dl)) else {
			println!("{doc}/{name}: not drawn");
			continue;
		};
		let d = mean_d(&a, &b);
		cases += 1;
		if d == 0.0 {
			same += 1;
		}
		println!("{doc}/{name}: document against dump mean d {d:.4}{}", if finish { " (finish passes left out)" } else { "" });
	}
	println!("document_path: {same} of {cases} frames the same bytes");
	assert!(cases > 0 || only.is_some(), "no case");
}

/// One document's effects as a frame source: the capture's scene (its dump) with the document's effects at each
/// frame.
struct Source<'a> {
	cap: &'a Capture,
	objects: &'a [Value],
	take: Take,
}

impl FrameSource for Source<'_> {
	fn frame(&mut self, frame: u32) -> Result<DrawList, GpuError> {
		let mut list = document_list(self.cap, self.objects, self.take.clone(), frame as f64, None).map_err(GpuError)?;
		if std::env::var("CC_EFFECTS_NO_FINISH").is_ok() {
			list.look.passes.clear();
		}
		Ok(list)
	}
}

struct Keep {
	frames: Vec<(u32, Pixels)>,
	want: Vec<u32>,
	count: u32,
}

impl VideoSink for Keep {
	fn begin(&mut self, _w: u32, _h: u32, _fps: f32, frames: u32) -> Result<(), GpuError> {
		self.count = frames;
		Ok(())
	}
	fn frame(&mut self, index: u32, pixels: &Pixels) -> Result<(), GpuError> {
		if self.want.contains(&index) {
			self.frames.push((index, pixels.clone()));
		}
		Ok(())
	}
	fn end(&mut self) -> Result<(), GpuError> {
		Ok(())
	}
}

/// `CC_EFFECTS_VIDEO=<doc>/<capture name>`: frames 0 ..= the capture's frame of that document through render_range
/// (the scene of the capture, the effects of each frame from the document); prints the frame count and time, and
/// writes the last frame to `<CC_EFFECTS_OUT>/<doc>/<name>.png` to compare with the JS frame (PORT-FULL.md line 4).
#[test]
fn video_range() {
	let (Some(inputs), Ok(which)) = (Inputs::from_env(), std::env::var("CC_EFFECTS_VIDEO")) else {
		eprintln!("video_range: skipped (CC_PICTURE_CORPUS, CC_PICTURE_JS and CC_EFFECTS_VIDEO are not all set)");
		return;
	};
	let (doc, name) = which.split_once('/').expect("<doc>/<name>");
	let cap = inputs.capture(doc, name).expect("capture");
	let document = cap.document(inputs.corpus()).expect("document");
	let objects = cc_gpu::effects::scene_objects(&document).0;
	let target = target_of(&cap);
	let mut source = Source { cap: &cap, objects: &objects, take: take_of(&inputs, doc, &document) };
	let mut sink = Keep { frames: vec![], want: vec![cap.frame], count: 0 };
	let gpu = Gpu::headless().expect("a GPU device");
	let mut r = GpuRenderer::new(gpu);
	let report = r.render_range(&mut source, 0, cap.frame, 24.0, target, &mut sink).expect("range");
	println!("video_range {which}: {} frames of {} asked, draw {:.0} ms ({:.1} ms a frame)", report.frames, cap.frame + 1, report.draw_ms, report.draw_ms / report.frames.max(1) as f64);
	let (_, ours) = sink.frames.last().expect("last frame");
	if let Ok(out) = std::env::var("CC_EFFECTS_OUT") {
		let dir = PathBuf::from(out).join(doc);
		std::fs::create_dir_all(&dir).unwrap();
		std::fs::write(dir.join(format!("{name}.png")), cc_gpu::png::encode_rgba(ours.width, ours.height, &ours.rgba)).unwrap();
		println!("video_range {which}: last frame written for compare.mjs");
	}
	assert_eq!(report.frames, cap.frame + 1);
	assert_eq!(sink.count, cap.frame + 1);
}

/// A trail ribbon (no recorded document has one): one additive red segment across the view, 2 m deep, drawn by the
/// effects pass on black with no tone curve and linear output; down the middle column every pixel's red is RIBBON
/// FRAGMENT's alpha `pow(sin(PI * across), 0.6)` at that pixel's height (within 2 of 255), nothing outside the segment.
#[test]
fn ribbon_profile() {
	let Ok(gpu) = Gpu::headless() else {
		eprintln!("ribbon_profile: skipped (no GPU)");
		return;
	};
	let mut r = GpuRenderer::new(gpu);
	let seg = cc_gpu::effects::Drawn::Segment { a0: [-10.0, -1.0, -2.0], b0: [-10.0, 1.0, -2.0], a1: [10.0, -1.0, -2.0], b1: [10.0, 1.0, -2.0], alpha0: 1.0, alpha1: 1.0, color: [1.0, 0.0, 0.0], additive: true };
	let mut list = DrawList {
		meshes: vec![],
		textures: vec![],
		materials: vec![],
		items: vec![],
		lights: vec![],
		camera: Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], projection: Projection::Perspective { fov_y_deg: 90.0, aspect: 1.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: false, shadows: ShadowKind::Off, background: Background::Color([0.0; 3]), environment: None, environment_intensity: 1.0, fog: None, samples: 1, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	};
	effect_meshes::add_to(&mut list, effect_meshes::effect_meshes(&[seg], 1.0));
	let target = Target { width: 64, height: 64 };
	let (p, log) = color(&mut r, &list, target).expect("drawn");
	println!("{:?}", log.iter().find(|(n, _)| *n == "effects"));
	let mut worst = 0f64;
	for row in 0..64u32 {
		// the pixel centre's height on the plane at 2 m (fov 90: ndc y = world y / 2), rows top first
		let ndc = 1.0 - (row as f64 + 0.5) / 32.0;
		let y = ndc * 2.0;
		let want = if y.abs() < 1.0 {
			let a = (std::f64::consts::PI * (y + 1.0) / 2.0).sin().powf(0.6);
			if a < 0.002 { 0.0 } else { a * 255.0 }
		} else {
			0.0
		};
		let got = p.rgba[((row * 64 + 32) * 4) as usize] as f64;
		worst = worst.max((got - want).abs());
	}
	println!("ribbon_profile: largest difference down the middle column {worst:.2} of 255");
	assert!(worst <= 2.0, "ribbon profile off by {worst}");
}
