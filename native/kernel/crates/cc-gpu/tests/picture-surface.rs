//! Lane picture-surface on its own (no corpus needed): the PMREM filter's properties, the surface look's params, the
//! glow fragment, the lit program on a lit draw list.
use cc_gpu::pmrem;

const REFERENCE: &str = include_str!("env-reference.wgsl");

#[test]
fn pmrem_constant_map_stays_constant() {
	let (w, h) = (128u32, 64u32);
	let c = [0.25f32, 0.5, 1.5];
	let px: Vec<f32> = (0..w * h).flat_map(|_| [c[0], c[1], c[2], 1.0]).collect();
	let p = pmrem::from_equirect(w, h, &px);
	assert_eq!((p.size, p.levels, p.width), (256, 6, 768));
	let mut worst = (0f32, (0, 0, 0, 0));
	for (l, f, x, y, t) in p.texels() {
		let e = (0..3).map(|k| ((t[k] - c[k]) / c[k]).abs()).fold(0f32, f32::max);
		if e > worst.0 {
			worst = (e, (l, f, x, y));
		}
	}
	assert!(worst.0 < 2e-3, "largest relative error {} at level, face, x, y {:?}", worst.0, worst.1);
}

/// The beauty of every traced capture (`calls[0].read`: the half-float beauty target before the finish, tone mapped
/// and encoded in the material), drawn by the port from the capture's dump without the look's screen passes, and
/// measured by the picture pass line. Runs with CC_PICTURE_CORPUS and CC_PICTURE_JS (else skipped); writes the pairs
/// to CC_PICTURE_SURFACE_OUT when set. The surface look's numbers reach the lit program as constants of the
/// capture's finish look (frame.rs has no per-material defines yet: port/picture-surface.md), so a material with its
/// own fill (the deck) draws with the shared one. Prints one line a capture and `picture-surface beauty: ...`.
#[test]
fn beauty_frames() {
	use cc_gpu::cases::Inputs;
	use cc_gpu::device::GpuRenderer;
	use cc_gpu::frame::{Output, Renderer, Target};
	use cc_gpu::surface_look::{surface_defines, Own, SurfaceSet};
	use cc_gpu::trace::half_to_f64;
	use std::collections::HashMap;
	let Some(inputs) = Inputs::from_env() else {
		eprintln!("beauty_frames: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let only = std::env::var("CC_PICTURE_SURFACE_ONLY").ok();
	let out = std::env::var_os("CC_PICTURE_SURFACE_OUT").map(std::path::PathBuf::from);
	let mut renderers: HashMap<String, GpuRenderer> = HashMap::new();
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
		let (mut list, _) = match cc_gpu::from_trace::draw_list(&cap) {
			Ok(x) => x,
			Err(e) => {
				not += 1;
				println!("{doc}/{name} beauty not drawn: {e}");
				continue;
			}
		};
		list.look.passes.clear();
		let surface = cap.dump.as_ref().and_then(|d| d.scene.get("finishLook")).filter(|f| !f.is_null()).and_then(|f| f.get("surface")).cloned();
		let set = SurfaceSet { defines: surface_defines(surface.as_ref(), Own::default()), ..Default::default() };
		// the environment light under a flat look reads only the PMREM's last level (the specular is off): baked here
		// as constants, made from the document's look (stage-environment.js, pmrem.rs) when the dump has an
		// environment, the look names no HDR map and a sky of its own
		let mut env_note = "";
		let mut env_wgsl = None;
		let has_env = cap.dump.as_ref().is_some_and(|d| d.scene.get("environment").is_some_and(|e| !e.is_null()));
		if has_env {
			env_note = " (environment not drawn)";
			if !set.defines.is_empty() {
				if let Some(baked) = baked_environment(&cap, &inputs) {
					env_wgsl = Some(baked);
					env_note = " (environment from the document)";
				}
			}
		}
		let key = format!("{}{}", cc_gpu::surface_look::stamp_of(&set.defines), env_wgsl.as_ref().map(|w| format!("{:x}", w.len() ^ w.bytes().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)) as usize)).unwrap_or_default());
		if renderers.len() > 8 && !renderers.contains_key(&key) {
			renderers.clear();
		}
		let renderer = renderers.entry(key).or_insert_with(|| {
			let mut r = GpuRenderer::new(cc_gpu::Gpu::headless().expect("a GPU device"));
			let p = set.params();
			let baked = format!(
				"fn cozy_surface_baked() -> CozySurface {{ var s: CozySurface; s.bands = {}; s.level = {:?}; s.fill_gain = {:?}; s.pool = {:?}; s.pool_at = {:?}; s.pool_soft = {:?}; s.reach = {:?}; s.lamp_stock = {}; s.plain = {}; return s; }}\n",
				p[0][0] > 0.5, p[0][1], p[0][2], p[0][3], p[1][0], p[1][1], p[1][2], p[1][3] > 0.5, p[2][0] > 0.5
			);
			let mut lit = cc_gpu::lit::WGSL.replace("let s = cozy_surface();", "let s = cozy_surface_baked();");
			if let Some(env) = &env_wgsl {
				lit = lit.replace("if (env_present()) {", "if (true) {").replace("cozy_ibl_irradiance(s, geometry_normal)", "cozy_ibl_irradiance_baked(s, geometry_normal)").replace("getIBLRadiance(", "getIBLRadiance_baked(");
				lit = format!("{env}{lit}");
			}
			r.lit_source = Some(format!("{baked}{lit}"));
			r
		});
		let target = Target { width: read.width, height: read.height };
		// a panic in the device (a draw it cannot make) is reported as not drawn, with its words
		let drawn_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| renderer.render(&list, target, Output::Color)));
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
		println!("{doc}/{name} beauty: {} mean {:.3} le8 {:.4} max {}{env_note}", if m.pass() { "pass" } else { "differs" }, m.mean, m.le8, m.max);
		if let Some(dir) = &out {
			std::fs::create_dir_all(dir.join(&doc)).unwrap();
			std::fs::write(dir.join(&doc).join(format!("{name}-beauty-js.png")), cc_gpu::png::encode_rgba(read.width, read.height, &reference)).unwrap();
			std::fs::write(dir.join(&doc).join(format!("{name}-beauty-rust.png")), cc_gpu::png::encode_rgba(pixels.width, pixels.height, &pixels.rgba)).unwrap();
		}
	}
	means.sort_by(f64::total_cmp);
	let median = means.get(means.len() / 2).copied().unwrap_or(f64::NAN);
	println!("picture-surface beauty: {drawn} drawn, {pass} pass, {} differ, {not} not drawn; median mean d {median:.3} (shadows {})", drawn - pass, if cc_gpu::lit::SHADOWS_IN { "in" } else { "stand-in: nothing shadowed" });
	assert!(drawn + not > 0, "no traced capture");
}

/// The PMREM's last level of the document's own environment map as WGSL constants, with the irradiance functions
/// that read it (the same face lookup and seamless bilinear filter as env_light.rs), or None when the look's map cannot be
/// made here (an HDR map, a theme sky).
fn baked_environment(cap: &cc_gpu::trace::Capture, inputs: &cc_gpu::cases::Inputs) -> Option<String> {
	use cc_doc::json::Value;
	let document = cap.document(inputs.corpus()).ok()?;
	let scene = cc_gpu::trace::active_scene(&document)?;
	let stage = scene.get("stage")?;
	let lighting = stage.get("lighting")?;
	if lighting.get("hdr").is_some_and(|h| !h.is_null()) {
		return None;
	}
	let sky = lighting.get("sky").and_then(Value::as_str)?;
	let spec = cc_gpu::pmrem::environment_spec(lighting, stage.get("keyLight").unwrap_or(&Value::Null), sky)?;
	let px = cc_gpu::pmrem::environment_pixels(&spec, cc_gpu::pmrem::ENV_WIDTH, cc_gpu::pmrem::ENV_HEIGHT);
	let p = cc_gpu::pmrem::from_equirect(cc_gpu::pmrem::ENV_WIDTH, cc_gpu::pmrem::ENV_HEIGHT, &px);
	let last = p.levels - 1;
	let ls = p.size >> last;
	let mut table = vec![];
	for f in 0..6 {
		for y in 0..ls {
			for x in 0..ls {
				let t = p.texel(last, f, x, y);
				table.push(format!("vec3<f32>({:?}, {:?}, {:?})", t[0], t[1], t[2]));
			}
		}
	}
	Some(format!(
		r#"
{REFERENCE}
const ENV_LAST = array<vec3<f32>, {n}>({list});
fn env_last_texel(t: vec4<i32>) -> vec3<f32> {{ return ENV_LAST[t.x * {ls} * {ls} + t.z * {ls} + t.y]; }}
fn env_last(d: vec3<f32>) -> vec3<f32> {{
	let n = {ls};
	let f = env_face_uv(d);
	let face = i32(f.z);
	let p = f.xy * f32(n) - 0.5;
	let i = vec2<i32>(floor(p));
	let t00 = env_tap(face, i.x, i.y, n);
	let t10 = env_tap(face, i.x + 1, i.y, n);
	let t01 = env_tap(face, i.x, i.y + 1, n);
	let t11 = env_tap(face, i.x + 1, i.y + 1, n);
	let on = vec4(f32(t00.w), f32(t10.w), f32(t01.w), f32(t11.w));
	return env_mix(env_last_texel(t00), env_last_texel(t10), env_last_texel(t01), env_last_texel(t11), on, p - floor(p));
}}
fn getIBLIrradiance_baked(normal: vec3<f32>) -> vec3<f32> {{ return PI * env_last(by_inverse_view(normal)) * light_info.environment.x; }}
// the radiance reads the last level too: under a flat look it is multiplied by a specular of 0
fn getIBLRadiance_baked(view_dir: vec3<f32>, normal: vec3<f32>, roughness: f32) -> vec3<f32> {{ return env_last(by_inverse_view(normal)) * light_info.environment.x; }}
fn cozy_ibl_irradiance_baked(s: CozySurface, geometry_normal: vec3<f32>) -> vec3<f32> {{
	if (!s.bands) {{ return getIBLIrradiance_baked(geometry_normal); }}
	let up = normalize((frame.view * vec4(0.0, 1.0, 0.0, 0.0)).xyz);
	let y = dot(geometry_normal, up);
	var side = geometry_normal - up * y;
	side /= max(length(side), 0.001);
	return mix(mix(getIBLIrradiance_baked(-up), getIBLIrradiance_baked(side), smoothstep(-0.52, -0.48, y)), getIBLIrradiance_baked(up), smoothstep(0.48, 0.52, y));
}}
"#,
		n = table.len(),
		list = table.join(", "),
		ls = ls
	))
}

/// The lit program on a draw list of its own: a white quad facing the camera, roughness 1, metalness 0, under an
/// ambient light of intensity pi. three gives diffuse = irradiance x (1/pi) x (1 - Fss Ess - Fms Ems) with the DFG
/// table's value at roughness 1 and N.V 1 (its last texel), so the pixel is the sRGB of 1 - Fss Ess - Fms Ems.
/// Prints the lane's sign line `picture-surface lit: ...` when the lit program drew.
#[test]
fn lit_program_draws_three_ambient_diffuse() {
	use cc_gpu::device::GpuRenderer;
	use cc_gpu::frame::*;
	let Ok(gpu) = cc_gpu::Gpu::headless() else { return };
	let mut r = GpuRenderer::new(gpu);
	let base = MaterialBase { opacity: 1.0, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: false };
	let mesh = Mesh {
		positions: vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]],
		normals: vec![[0.0, 0.0, 1.0]; 4],
		uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
		indices: vec![0, 1, 2, 0, 2, 3],
		topology: Some(Topology::Triangles),
		..Default::default()
	};
	let list = DrawList {
		meshes: vec![mesh],
		textures: vec![],
		materials: vec![Material::Standard { base, color: [1.0; 3], roughness: 1.0, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, normal_map: None, roughness_map: None, env_map_intensity: 1.0 }],
		items: vec![Item { mesh: MeshId(0), transform: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], materials: vec![MaterialId(0)], pick: PickId(1), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: false, render_order: 0, layer: Layer::Both }],
		lights: vec![Light::Ambient { color: [1.0; 3], intensity: std::f32::consts::PI }],
		camera: Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 3.0, 1.0], projection: Projection::Perspective { fov_y_deg: 45.0, aspect: 1.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: true, shadows: ShadowKind::Off, background: Background::Color([0.0; 3]), environment: None, environment_intensity: 1.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	};
	let c = r.render(&list, Target { width: 32, height: 32 }, Output::Color).expect("the lit program draws");
	// DFGLUTData.js, the last texel (roughness 1, N.V 1): 0x3586, 0x049f
	let (fx, fy) = (cc_gpu::trace::half_to_f64(0x3586), cc_gpu::trace::half_to_f64(0x049f));
	let single = 0.04 * fx + fy;
	let ems = 1.0 - (fx + fy);
	let favg = 0.04 + 0.96 * 0.047619;
	let multi = single * favg / (1.0 - ems * favg) * ems;
	let want = (cc_gpu::output::srgb_encode((1.0 - single - multi) as f32) * 255.0).round() as i32;
	let i = ((16 * 32 + 16) * 4) as usize;
	let got = c.rgba[i] as i32;
	println!("picture-surface lit: drawn, centre {got} of 255, three's ambient diffuse {want}");
	assert!((got - want).abs() <= 1, "centre {got}, want {want}");
	assert!(r.skipped.is_empty(), "{:?}", r.skipped);
}

/// The module checks' case labels summed: how many materials and halos stand behind the cases (with the corpus).
#[test]
fn module_check_counts() {
	let Some(inputs) = cc_gpu::cases::Inputs::from_env() else { return };
	let num_in = |label: &str, open: &str| -> u64 {
		label.rfind(open).and_then(|i| label[i + open.len()..].split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse().ok()).unwrap_or(0)
	};
	let looks = cc_gpu::material_look::check(&inputs);
	let dumped: u64 = looks.iter().filter(|r| r.case.contains("object materials (")).map(|r| num_in(&r.case, " of ")).sum();
	let surface = cc_gpu::surface_look::check(&inputs);
	let lit: u64 = surface.iter().map(|r| num_in(&r.case, "(")).sum();
	let glow = cc_gpu::glow::check(&inputs);
	let glow_mats: u64 = glow.iter().map(|r| num_in(&r.case, ", ")).sum();
	println!("picture-surface counts: dumped object materials {dumped} in {} documents; lit materials under the surface look {lit} in {} captures; glow halos {} with {glow_mats} lit materials", looks.iter().filter(|r| r.case.contains("object materials (")).count(), surface.len(), glow.len());
}

/// The PMREM against three's own (stage-sky.jsx environmentMap in a headless Chrome: environmentPixels, half floats,
/// PMREMGenerator.fromEquirectangular, every level of every face read back). Runs with CC_SURFACE_PMREM, the oracle's
/// `pmrem.jsonl` (else skipped). Per environment: environmentPixels within 1e-5 (the JS ran in node), then every
/// texel of every level against three's; a texel is the same when every channel is within two half-float rounding
/// steps (2^-9 relative: the GPU and the port each round to half after every pass) or 1e-4. Prints one line a level and environment and `picture-surface pmrem: ...`.
#[test]
fn pmrem_against_three() {
	use cc_doc::json::{self, Value};
	let Some(path) = std::env::var_os("CC_SURFACE_PMREM") else {
		eprintln!("pmrem_against_three: skipped (CC_SURFACE_PMREM is not set)");
		return;
	};
	let text = std::fs::read_to_string(&path).expect("pmrem.jsonl");
	let floats = |v: &Value| -> Vec<f32> { cc_gpu::cases::b64_decode(v.as_str().unwrap()).unwrap().chunks(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() };
	let v3 = |v: Option<&Value>| -> [f64; 3] {
		let a = v.and_then(Value::as_arr).unwrap();
		[0, 1, 2].map(|i| a[i].as_f64().unwrap())
	};
	let (mut envs, mut pixels_same, mut texels, mut same_texels) = (0u32, 0u32, 0u64, 0u64);
	let mut worst_level = vec![0f64; 8];
	let mut share_level = vec![(0u64, 0u64); 8];
	for line in text.lines().filter(|l| !l.is_empty()) {
		let r = json::parse(line).expect("a line");
		let s = r.get("spec").unwrap();
		let spec = pmrem::EnvSpec { horizon: v3(s.get("horizon")), zenith: v3(s.get("zenith")), ground: v3(s.get("ground")), sun_direction: v3(s.path(&["sun", "direction"])), sun_color: v3(s.path(&["sun", "color"])) };
		envs += 1;
		let js_px = floats(r.get("pixels").unwrap());
		let px = pmrem::environment_pixels(&spec, pmrem::ENV_WIDTH, pmrem::ENV_HEIGHT);
		let px_bad = js_px.iter().zip(&px).filter(|(a, b)| (**a as f64 - **b as f64).abs() > 1e-5 * (1f64).max(a.abs() as f64)).count();
		if px_bad == 0 && js_px.len() == px.len() {
			pixels_same += 1;
		}
		let port = pmrem::from_equirect(pmrem::ENV_WIDTH, pmrem::ENV_HEIGHT, &js_px);
		let size = r.get("size").and_then(Value::as_f64).unwrap() as u32;
		assert_eq!((port.size, port.levels), (size, r.get("faces").and_then(Value::as_arr).unwrap().len() as u32));
		for (l, faces) in r.get("faces").and_then(Value::as_arr).unwrap().iter().enumerate() {
			let js = floats(faces);
			let ls = size >> l;
			let (mut n_same, mut worst, mut mean) = (0u64, 0f64, 0f64);
			for face in 0..6u32 {
				for y in 0..ls {
					for x in 0..ls {
						let i = (((face * ls * ls) + y * ls + x) * 3) as usize;
						let t = port.texel(l as u32, face, x, y);
						let mut ok = true;
						for k in 0..3 {
							let (a, b) = (js[i + k] as f64, t[k] as f64);
							let d = (a - b).abs();
							let rel = d / a.abs().max(1e-3);
							worst = worst.max(rel);
							mean += rel;
							if d > 1e-4 && d > 2f64.powi(-9) * a.abs().max(b.abs()) {
								ok = false;
							}
						}
						n_same += ok as u64;
					}
				}
			}
			let n = 6 * (ls as u64) * (ls as u64);
			texels += n;
			same_texels += n_same;
			worst_level[l] = worst_level[l].max(worst);
			share_level[l].0 += n_same;
			share_level[l].1 += n;
			println!("env {envs} level {l} ({ls}): {n_same} of {n} texels the same, largest relative difference {worst:.2e}, mean {:.2e} (environmentPixels {})", mean / (3 * n) as f64, if px_bad == 0 { "same" } else { "differs" });
		}
	}
	for (l, (s, n)) in share_level.iter().enumerate().filter(|(_, (_, n))| *n > 0) {
		println!("level {l}: {s} of {n} texels the same, largest relative difference {:.2e}", worst_level[l]);
	}
	println!("picture-surface pmrem: {envs} environments, environmentPixels {pixels_same} of {envs} the same, PMREM texels {same_texels} of {texels} the same");
}

/// env_light.rs's atlas reader on the GPU against three's PMREM: the PMREM of the oracle's first environment (made
/// by the port, `pmrem::from_equirect`) is uploaded as the atlas, and `env_sample` at the centre of every texel of
/// every level, at that level's lod, must give three's texel there (the same tolerance as `pmrem_against_three`).
/// This checks the atlas's layout and the faces' orientation end to end. Runs with CC_SURFACE_PMREM (else skipped).
#[test]
fn env_light_reads_three_pmrem() {
	use cc_doc::json::{self, Value};
	let Some(path) = std::env::var_os("CC_SURFACE_PMREM") else {
		eprintln!("env_light_reads_three_pmrem: skipped (CC_SURFACE_PMREM is not set)");
		return;
	};
	let text = std::fs::read_to_string(&path).expect("pmrem.jsonl");
	let r = json::parse(text.lines().next().unwrap()).unwrap();
	let floats = |v: &Value| -> Vec<f32> { cc_gpu::cases::b64_decode(v.as_str().unwrap()).unwrap().chunks(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() };
	let px = floats(r.get("pixels").unwrap());
	let atlas = pmrem::from_equirect(pmrem::ENV_WIDTH, pmrem::ENV_HEIGHT, &px);
	let faces: Vec<Vec<f32>> = r.get("faces").and_then(Value::as_arr).unwrap().iter().map(floats).collect();
	// one query a texel: direction and lod
	let mut queries: Vec<f32> = vec![];
	let mut want: Vec<[f32; 3]> = vec![];
	for (l, js) in faces.iter().enumerate() {
		let ls = atlas.size >> l;
		for face in 0..6u32 {
			for y in 0..ls {
				for x in 0..ls {
					let d = pmrem::face_direction(face as usize, (x as f32 + 0.5) / ls as f32, (y as f32 + 0.5) / ls as f32);
					queries.extend_from_slice(&[d[0], d[1], d[2], l as f32]);
					let i = (((face * ls * ls) + y * ls + x) * 3) as usize;
					want.push([js[i], js[i + 1], js[i + 2]]);
				}
			}
		}
	}
	let gpu = cc_gpu::Gpu::headless().expect("a device");
	let got = read_atlas(&gpu, &atlas, &queries, false);
	let mut same = 0usize;
	let mut worst = 0f64;
	for (i, w) in want.iter().enumerate() {
		let mut ok = true;
		for k in 0..3 {
			let (a, b) = (w[k] as f64, got[i * 4 + k] as f64);
			let d = (a - b).abs();
			worst = worst.max(d / a.abs().max(1e-3));
			if d > 1e-4 && d > 2f64.powi(-9) * a.abs().max(b.abs()) {
				ok = false;
			}
		}
		same += ok as usize;
	}
	println!("picture-surface env_light: {same} of {} texel centres give three's texel, largest relative difference {worst:.2e}", want.len());
	assert!(same * 100 >= want.len() * 99, "the atlas reader does not give three's texels: {same} of {}", want.len());
}

/// A non-uniform texture at every level makes wrong face, orientation,
/// corner or row offsets visible. Include fractional lods and exact ties.
#[test]
fn padded_environment_matches_the_seamless_filter() {
	let Ok(gpu) = cc_gpu::Gpu::headless() else {
		eprintln!("padded_environment_matches_the_seamless_filter: skipped (no GPU)");
		return;
	};
	let (size, levels) = (256u32, 6);
	let (width, height) = (3 * size, (0..levels).map(|l| 2 * (size >> l)).sum::<u32>());
	let rgba = (0..width * height).flat_map(|i| [(i % width) as f32, (i / width) as f32, (i % 257) as f32, 1.0]).collect();
	let atlas = pmrem::CubeUv { width, height, rgba, size, levels };
	let mut queries = Vec::new();
	for lod in [0.0, 0.375, 1.0, 1.75, 2.0, 2.25, 3.0, 3.5, 4.0, 4.875, 5.0] {
		for face in 0..6 {
			for y in 0..=64 {
				for x in 0..=64 {
					let [dx, dy, dz] = pmrem::face_direction(face, x as f32 / 64.0, y as f32 / 64.0);
					queries.extend_from_slice(&[dx, dy, dz, lod]);
				}
			}
		}
	}
	let original = read_atlas(&gpu, &atlas, &queries, true);
	let packed = read_atlas(&gpu, &atlas, &queries, false);
	assert!(original.iter().any(|v| *v > 100.0));
	for (i, (a, b)) in original.iter().zip(&packed).enumerate() {
		assert!((a - b).abs() < 1e-4, "sample {:?}, channel {}: {a} vs {b}", &queries[i / 4 * 4..i / 4 * 4 + 4], i % 4);
	}
	println!("{} filtered samples matched the unpadded cube", queries.len() / 4);
}

fn read_atlas(gpu: &cc_gpu::Gpu, atlas: &pmrem::CubeUv, queries: &[f32], reference: bool) -> Vec<f32> {
	use wgpu::util::DeviceExt;
	let sample = if reference { "ref_sample" } else { "env_sample" };
	let source = format!(
		r#"
struct LightInfo {{ environment: vec4<f32>, env_rotation: mat3x3<f32> }}
@group(0) @binding(0) var<uniform> light_info: LightInfo;
@group(0) @binding(1) var env_map: texture_2d<f32>;
@group(0) @binding(2) var env_sampler: sampler;
@group(0) @binding(3) var<storage, read> queries: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> answers: array<vec4<f32>>;
struct Frame {{ view: mat4x4<f32> }}
var<private> frame: Frame;
struct CozySurface {{ bands: bool }}
const PI: f32 = 3.141592653589793;
fn pow4(x: f32) -> f32 {{ let x2 = x * x; return x2 * x2; }}
fn by_inverse_view(d: vec3<f32>) -> vec3<f32> {{ return d; }}
{}
{REFERENCE}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
	if (id.x >= arrayLength(&queries)) {{ return; }}
	let q = queries[id.x];
	answers[id.x] = vec4({sample}(q.xyz, q.w), 1.0);
}}
"#,
		cc_gpu::env_light::WGSL
	);
	let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("env_light probe"), source: wgpu::ShaderSource::Wgsl(source.into()) });
	let view = if reference {
		let tex = gpu.device.create_texture_with_data(
			&gpu.queue,
			&wgpu::TextureDescriptor { label: Some("atlas"), size: wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba32Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
			wgpu::util::TextureDataOrder::LayerMajor,
			&atlas.rgba.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(),
		);
		tex.create_view(&Default::default())
	} else {
		cc_gpu::env_light::upload(gpu, atlas, "probe")
	};
	let info: Vec<u8> = [
		1.0f32, 1.0, atlas.size as f32, 0.0,
		1.0, 0.0, 0.0, 0.0,
		0.0, 1.0, 0.0, 0.0,
		0.0, 0.0, 1.0, 0.0,
	].iter().flat_map(|v| v.to_le_bytes()).collect();
	let info = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &info, usage: wgpu::BufferUsages::UNIFORM });
	let qb = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &queries.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(), usage: wgpu::BufferUsages::STORAGE });
	let size = (queries.len() * 4) as u64;
	let ab = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
	let rb = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
	let pipeline = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
	let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
		label: None,
		layout: &pipeline.get_bind_group_layout(0),
		entries: &[
			wgpu::BindGroupEntry { binding: 0, resource: info.as_entire_binding() },
			wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
			wgpu::BindGroupEntry { binding: 3, resource: qb.as_entire_binding() },
			wgpu::BindGroupEntry { binding: 4, resource: ab.as_entire_binding() },
		],
	});
	let mut enc = gpu.device.create_command_encoder(&Default::default());
	{
		let mut pass = enc.begin_compute_pass(&Default::default());
		pass.set_pipeline(&pipeline);
		pass.set_bind_group(0, &group, &[]);
		pass.dispatch_workgroups(((queries.len() / 4) as u32).div_ceil(64), 1, 1);
	}
	enc.copy_buffer_to_buffer(&ab, 0, &rb, 0, size);
	gpu.queue.submit([enc.finish()]);
	let slice = rb.slice(..);
	slice.map_async(wgpu::MapMode::Read, |_| {});
	gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("poll");
	let got: Vec<f32> = slice.get_mapped_range().expect("mapped").chunks(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
	got
}
