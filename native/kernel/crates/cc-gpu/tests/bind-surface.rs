//! Lane bind-surface (PORT-BIND.md): the environment light, the surface look, transparency and transmission drawn by
//! the device through the pass graph.
//!
//! Lane tests (no corpus): a transparent double-sided pane draws (it panicked before), the environment pass lights a
//! surface the lights leave dark, the transmission pass shows what is behind a see-through pane.
//!
//! Corpus measures (`CC_PICTURE_CORPUS`, `CC_PICTURE_JS`; skipped without them):
//! - `frames`: every capture of the JS run drawn as `examples/picture-oracle.rs` draws it, the list completed as a
//!   producer completes it (the stage's environment from the document by `pmrem::stage_environment`, the finish's
//!   surface as the `stage-finish.js` pass params `device::surface_of_list` reads), written to
//!   `CC_BIND_SURFACE_OUT/<doc>/<name>.png` for `tools/oracle/picture/compare.mjs`. `CC_GPU_PASSES_OFF=environment`
//!   draws the same lists without the pass. Prints `bind-surface frames: N drawn, M not`.
//! - `beauty`: the beauty read-backs of the traced captures (calls[0].read: the scene before the finish) drawn by
//!   the graph's passes up to the scene (shadow maps, environment, scene) with no bake: the environment and the
//!   surface look reach the lit program through the device. Prints one line a capture and `bind-surface beauty: ...`;
//!   with `CC_BIND_SURFACE_SHEETS` writes one image a capture there (the JS left, the port right).
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::*;
use cc_gpu::Gpu;

fn base(transparent: bool, side: Side) -> MaterialBase {
	MaterialBase { opacity: if transparent { 0.5 } else { 1.0 }, transparent, side, blend: Blend::Normal, depth_test: true, depth_write: !transparent, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: false }
}

fn quad(z: f32, half: f32) -> Mesh {
	let p = [[-half, -half, z], [half, -half, z], [half, half, z], [-half, half, z]];
	Mesh { positions: p.to_vec(), normals: vec![[0.0, 0.0, 1.0]; 4], uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], colors: vec![], indices: vec![0, 1, 2, 0, 2, 3], groups: vec![], topology: None }
}

fn item(mesh: u32, material: u32) -> Item {
	Item { mesh: MeshId(mesh), transform: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], materials: vec![MaterialId(material)], pick: PickId(1), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: false, render_order: 0, layer: Layer::Both }
}

fn standard(color: Rgb, b: MaterialBase) -> Material {
	Material::Standard { base: b, color, roughness: 1.0, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, normal_map: None, roughness_map: None, env_map_intensity: 1.0 }
}

fn list(meshes: Vec<Mesh>, materials: Vec<Material>, items: Vec<Item>, lights: Vec<Light>) -> DrawList {
	DrawList {
		meshes,
		textures: vec![],
		materials,
		items,
		lights,
		camera: Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 3.0, 1.0], projection: Projection::Perspective { fov_y_deg: 50.0, aspect: 1.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: true, shadows: ShadowKind::Off, background: Background::Color([0.0; 3]), environment: None, environment_intensity: 1.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	}
}

fn centre(p: &Pixels) -> [u8; 4] {
	let i = ((p.height / 2 * p.width + p.width / 2) * 4) as usize;
	[p.rgba[i], p.rgba[i + 1], p.rgba[i + 2], p.rgba[i + 3]]
}

const T: Target = Target { width: 64, height: 64 };

/// device.rs drew a transparent double-sided material in two passes with pipelines never made and panicked ("no
/// entry found for key"; 8714deb27b52d340/toon-f119's glass pane). Now both culls' pipelines are made.
#[test]
fn transparent_double_sided_draws() {
	let mut r = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let l = list(vec![quad(0.0, 1.0)], vec![Material::Basic { base: base(true, Side::Double), color: [1.0, 0.0, 0.0], map: None }], vec![item(0, 0)], vec![]);
	let p = r.render(&l, T, Output::Color).expect("drawn");
	let c = centre(&p);
	println!("bind-surface double-sided: centre {c:?}");
	assert!(c[0] > 100 && c[1] < 20, "a half see-through red pane over black: {c:?}");
}

/// The environment pass: a white surface with no light is black without an environment and lit by a constant
/// environment of 0.5 (its diffuse is about 0.5 x (1 - the specular's share)).
#[test]
fn environment_lights_a_surface() {
	let mut r = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let mut l = list(vec![quad(0.0, 1.0)], vec![standard([1.0; 3], base(false, Side::Front))], vec![item(0, 0)], vec![]);
	let dark = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	let (w, h) = (64u32, 32u32);
	l.ext.environment_source = Some(FloatTexture { width: w, height: h, rgba: (0..w * h).flat_map(|_| [0.5f32, 0.5, 0.5, 1.0]).collect() });
	let t0 = std::time::Instant::now();
	let lit = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	let made = t0.elapsed().as_secs_f64() * 1000.0;
	let t1 = std::time::Instant::now();
	let again = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	let kept = t1.elapsed().as_secs_f64() * 1000.0;
	assert_eq!(lit, again, "the kept atlas draws the same");
	println!("bind-surface environment: centre without {dark:?}, with {lit:?}; frame with the prefilter {made:.1} ms, with the kept atlas {kept:.1} ms");
	assert!(dark[0] < 3, "no light, no environment: black ({dark:?})");
	// sRGB of about 0.5 x 0.96: 184..190
	assert!((175..=195).contains(&lit[0]), "the environment lights the surface ({lit:?})");
}

/// The transmission pass: a clear glass pane (transmission 1) in front of a red wall shows the wall; without the
/// pass (t4 white) it showed white.
#[test]
fn transmission_shows_what_is_behind() {
	let mut r = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let glass = Material::Physical { base: base(false, Side::Front), color: [1.0; 3], roughness: 0.0, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, clearcoat: 0.0, clearcoat_roughness: 0.0, transmission: 1.0, thickness: 0.0, ior: 1.5, sheen: 0.0, sheen_color: [0.0; 3] };
	let red = Material::Basic { base: base(false, Side::Front), color: [1.0, 0.0, 0.0], map: None };
	let l = list(vec![quad(-1.0, 4.0), quad(0.0, 1.0)], vec![red, glass], vec![item(0, 0), item(1, 1)], vec![]);
	let c = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	println!("bind-surface transmission: centre {c:?}");
	assert!(c[0] > 200 && c[1] < 40 && c[2] < 40, "the red wall through the glass: {c:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// Corpus measures

/// What a producer adds to the oracle's list (`from_trace` reads the dump only): the stage's environment and the
/// finish's surface as pass params. Answers what it added.
fn complete(list: &mut DrawList, cap: &cc_gpu::trace::Capture, extra: &cc_gpu::from_trace::Extra, inputs: &cc_gpu::cases::Inputs) -> String {
	use cc_doc::json::Value;
	let mut said = vec![];
	if let Ok(document) = cap.document(inputs.corpus()) {
		let stage = cc_gpu::trace::active_scene(&document).and_then(|s| s.get("stage")).cloned().unwrap_or(Value::Null);
		if let Some(e) = cc_gpu::pmrem::stage_environment(&stage, false, false) {
			list.ext.environment_source = Some(e.source);
			list.look.environment_intensity = e.intensity;
			list.ext.environment_rotation = Some(e.rotation);
			said.push("environment");
		}
	}
	let surface = extra.finish_look.as_ref().and_then(|f| f.get("surface")).filter(|s| !s.is_null());
	if let (Some(s), Some(pass)) = (surface, list.look.passes.iter_mut().find(|p| p.program == "stage-finish.js")) {
		if s.get("plain").and_then(Value::as_bool) == Some(true) {
			pass.params.push(("surface.plain".into(), Param::Bool(true)));
			said.push("plain surface");
		} else if let Some(Value::Obj(b)) = s.get("bands") {
			for (k, v) in b {
				if let Some(x) = v.as_f64() {
					pass.params.push((format!("surface.bands.{k}"), Param::Float(x as f32)));
				}
			}
			said.push("bands surface");
		}
	}
	said.join(", ")
}

#[test]
fn frames() {
	let Some(inputs) = cc_gpu::cases::Inputs::from_env() else {
		eprintln!("frames: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let Some(out) = std::env::var_os("CC_BIND_SURFACE_OUT").map(std::path::PathBuf::from) else {
		eprintln!("frames: skipped (CC_BIND_SURFACE_OUT is not set)");
		return;
	};
	let only = std::env::var("CC_BIND_SURFACE_ONLY").ok();
	let mut renderer = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let (mut drawn, mut failed) = (0, 0);
	let t0 = std::time::Instant::now();
	for (doc, name) in inputs.captures() {
		if only.as_ref().is_some_and(|o| !format!("{doc}/{name}").contains(o.as_str())) {
			continue;
		}
		let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<String, String> {
			let capture = inputs.capture(&doc, &name)?;
			let (mut list, extra) = cc_gpu::from_trace::draw_list(&capture)?;
			let added = complete(&mut list, &capture, &extra, &inputs);
			let target = capture.dump.as_ref().and_then(|d| d.target.as_ref()).map(|t| Target { width: t.num("width").unwrap_or(1920.0) as u32, height: t.num("height").unwrap_or(1080.0) as u32 }).unwrap_or(Target { width: 1920, height: 1080 });
			let output = match capture.pass.as_deref() {
				Some("depth") => Output::Depth,
				Some("normal") => Output::Normal,
				_ => Output::Color,
			};
			let pixels = cc_gpu::frame::Renderer::render(&mut renderer, &list, target, output).map_err(|e| e.0)?;
			std::fs::create_dir_all(out.join(&doc)).map_err(|e| e.to_string())?;
			std::fs::write(out.join(&doc).join(format!("{name}.png")), cc_gpu::png::encode_rgba(pixels.width, pixels.height, &pixels.rgba)).map_err(|e| e.to_string())?;
			Ok(added)
		}));
		match result {
			Ok(Ok(added)) => {
				drawn += 1;
				println!("{doc}/{name} drawn ({added})");
			}
			Ok(Err(why)) => {
				failed += 1;
				println!("{doc}/{name} not drawn: {why}");
			}
			Err(p) => {
				failed += 1;
				let why = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
				println!("{doc}/{name} not drawn: the device panicked: {why}");
			}
		}
	}
	println!("bind-surface frames: {drawn} drawn, {failed} not, {:.1} s", t0.elapsed().as_secs_f64());
}

#[test]
fn beauty() {
	use cc_gpu::trace::half_to_f64;
	let Some(inputs) = cc_gpu::cases::Inputs::from_env() else {
		eprintln!("beauty: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let sheets = std::env::var_os("CC_BIND_SURFACE_SHEETS").map(std::path::PathBuf::from);
	let only = std::env::var("CC_BIND_SURFACE_ONLY").ok();
	let off = std::env::var("CC_GPU_PASSES_OFF").unwrap_or_default();
	let mut renderer = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let (mut drawn, mut pass, mut not) = (0u32, 0u32, 0u32);
	let mut means = vec![];
	for (doc, name) in inputs.captures() {
		if !(name.starts_with("toon-") || name.starts_with("plain-") || name.starts_with("off-")) {
			continue;
		}
		if only.as_ref().is_some_and(|o| !format!("{doc}/{name}").contains(o.as_str())) {
			continue;
		}
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Some(read) = cap.calls.first().filter(|c| c.is_scene && c.dump == Some(0)).and_then(|c| c.read.clone()) else { continue };
		let (mut list, extra) = match cc_gpu::from_trace::draw_list(&cap) {
			Ok(x) => x,
			Err(e) => {
				not += 1;
				println!("{doc}/{name} beauty not drawn: {e}");
				continue;
			}
		};
		let added = complete(&mut list, &cap, &extra, &inputs);
		let target = Target { width: read.width, height: read.height };
		// the graph's passes up to the scene (the beauty is read before the finish's passes)
		let drawn_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Pixels, GpuError> {
			let mut f = cc_gpu::graph::Frame { list: &list, target, res: Default::default(), scene: None, normal: None, prepass_depth: None, marks: None, out: None, log: vec![] };
			for (pass_name, run) in cc_gpu::graph::PASSES.iter().take(3) {
				if *pass_name != "scene" && off.split(',').any(|o| o.trim() == *pass_name) {
					continue;
				}
				run(&mut renderer, &mut f)?;
			}
			let scene = f.scene.take().ok_or_else(|| GpuError("no scene".into()))?;
			let mut rgba = cc_gpu::device::read_texture(&renderer.gpu, &scene.color, target.width, target.height, 4);
			cc_gpu::measure::flip_rows(&mut rgba, target.width, target.height);
			Ok(Pixels { width: target.width, height: target.height, rgba })
		}));
		let pixels = match drawn_result {
			Ok(Ok(p)) => p,
			Ok(Err(e)) => {
				not += 1;
				println!("{doc}/{name} beauty not drawn: {}", e.0);
				continue;
			}
			Err(p) => {
				not += 1;
				let why = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
				println!("{doc}/{name} beauty not drawn: the device panicked: {why}");
				continue;
			}
		};
		let Ok(bytes) = read.pixels.bytes(&cap.run) else { continue };
		let mut reference: Vec<u8> = match read.pixels.array.as_str() {
			"Uint16Array" => bytes.chunks_exact(2).map(|b| (half_to_f64(u16::from_le_bytes([b[0], b[1]])).clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8).collect(),
			_ => bytes.clone(),
		};
		cc_gpu::measure::flip_rows(&mut reference, read.width, read.height);
		let Some(m) = cc_gpu::measure::picture(&reference, &pixels.rgba) else { continue };
		drawn += 1;
		if m.pass() {
			pass += 1;
		}
		means.push(m.mean);
		println!("{doc}/{name} beauty: {} mean {:.3} le8 {:.4} max {} ({added})", if m.pass() { "pass" } else { "differs" }, m.mean, m.le8, m.max);
		if let Some(dir) = &sheets {
			// the JS left, the port right, at half size, a 16 px grey gutter between
			let (w, h) = (read.width / 2, read.height / 2);
			let g = 16;
			let sw = w * 2 + g;
			let mut img = vec![128u8; (sw * h * 4) as usize];
			for (src, x0) in [(&reference, 0), (&pixels.rgba, w + g)] {
				for y in 0..h {
					for x in 0..w {
						let s = (((y * 2) * read.width + x * 2) * 4) as usize;
						let d = ((y * sw + x0 + x) * 4) as usize;
						img[d..d + 3].copy_from_slice(&src[s..s + 3]);
						img[d + 3] = 255;
					}
				}
			}
			std::fs::create_dir_all(dir).unwrap();
			std::fs::write(dir.join(format!("{doc}-{name}-beauty.png")), cc_gpu::png::encode_rgba(sw, h, &img)).unwrap();
		}
	}
	means.sort_by(f64::total_cmp);
	let median = means.get(means.len() / 2).copied().unwrap_or(f64::NAN);
	println!("bind-surface beauty: {drawn} drawn, {pass} pass, {} differ, {not} not drawn; median mean d {median:.3}", drawn - pass);
	assert!(drawn + not > 0, "no traced capture");
}

/// cc-shape's `run::preset_transmission` names one material (glass); `material_look::part_transmission` reads the
/// presets' own numbers. Both answer the same for every preset, an unknown name and no name, so the deletion changes
/// no `castShadow` (port/bind-surface.md, "Deletions": the binding is the join's).
#[test]
fn part_transmission_is_the_presets() {
	use cc_doc::json::Value;
	let names = ["clay", "wood", "straw", "stone", "brick", "concrete", "metal", "glass", "ceramic", "plastic", "rubber", "fabric", "paper", "foliage", "no such preset"];
	for n in names {
		let part = Value::Obj(vec![("material".into(), Value::str(n))]);
		let named = if n == "glass" { 1.0 } else { 0.0 };
		assert_eq!(cc_gpu::material_look::part_transmission(&part), named, "{n}");
	}
	assert_eq!(cc_gpu::material_look::part_transmission(&Value::Obj(vec![])), 0.0);
	println!("bind-surface part transmission: {} names the same", names.len() + 1);
}
