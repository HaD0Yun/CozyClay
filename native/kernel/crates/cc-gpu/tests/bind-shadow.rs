//! Lane bind-shadow: the shadow maps pass of the graph (graph/shadow_maps.rs) against the JS original.

/// What the corpus holds for the pass: per capture the casting lights of its draw list (kind, map size) and whether
/// the key's box before the draw is already the box after it. Prints counts (CC_PICTURE_CORPUS, CC_PICTURE_JS).
#[test]
fn probe_casting_lights() {
	use cc_gpu::cases::Inputs;
	use cc_gpu::frame::Light;
	let Some(inputs) = Inputs::from_env() else { return };
	if std::env::var("CC_BIND_SHADOW_PROBE").is_err() {
		return;
	}
	let mut kinds: std::collections::BTreeMap<String, u32> = Default::default();
	let (mut caps, mut key_first, mut pre_same) = (0, 0, 0);
	for (doc, name) in inputs.captures() {
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Some(dump) = &cap.dump else { continue };
		let Ok((list, _)) = cc_gpu::from_trace::draw_list(&cap) else { continue };
		caps += 1;
		let mut sig = vec![];
		for l in &list.lights {
			match l {
				Light::Directional { shadow: Some(s), .. } => sig.push(format!("D{}", s.map_size)),
				Light::Point { shadow: Some(s), .. } => sig.push(format!("P{}", s.map_size)),
				Light::Spot { shadow: Some(s), .. } => sig.push(format!("S{}", s.map_size)),
				_ => {}
			}
		}
		if std::env::var("CC_BIND_SHADOW_PROBE").as_deref() == Ok("list") {
			println!("sig {doc}/{name} {}", sig.join(" "));
		}
		*kinds.entry(sig.join(" ")).or_default() += 1;
		let lights: Vec<&cc_gpu::trace::Node> = dump.nodes.iter().filter(|n| n.light.is_some() && n.shown).collect();
		let first_dir = lights.iter().find(|n| n.kind == "DirectionalLight" && n.cast_shadow);
		if first_dir.is_some_and(|n| n.owner == cc_gpu::trace::Owner::None) {
			key_first += 1;
		}
		if let (Some(key), Some(fit)) = (cc_gpu::shadow_fit::key_light_node(dump), cc_gpu::shadow_fit::fit_dump(&cap, dump)) {
			let c = key.light.as_ref().and_then(|l| l.raw.path(&["shadow", "camera"]).cloned());
			let g = |k: &str| c.as_ref().and_then(|c| c.get(k)).and_then(cc_doc::json::Value::as_f64).unwrap_or(f64::NAN);
			if [g("left"), g("right"), g("top"), g("bottom"), g("near"), g("far")] == [fit.left, fit.right, fit.top, fit.bottom, fit.near, fit.far] {
				pre_same += 1;
			}
		}
	}
	println!("captures {caps}, key is the first casting directional {key_first}, key box before the draw = fit {pre_same}");
	for (k, n) in kinds {
		println!("  [{k}] {n}");
	}
}

/// Every casting light's shadow camera as the pass makes it from the capture's draw list (`shadow::casting_lights`:
/// the key fitted from the list's camera and casters, the others by three's updateMatrices) against the JS's camera
/// after the draw (`after.shadows`: projection, view, matrix, relative 1e-5 as f32 numbers allow). Lights under a
/// hidden group are not in the list. Prints `bind-shadow cameras: ...` and the kinds of difference.
#[test]
fn cameras_from_the_list() {
	use cc_gpu::cases::Inputs;
	let Some(inputs) = Inputs::from_env() else {
		eprintln!("cameras_from_the_list: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let close = |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-5 * 1f64.max(y.abs()));
	let (mut same, mut differ) = (0u32, 0u32);
	let mut why: std::collections::BTreeMap<String, u32> = Default::default();
	for (doc, name) in inputs.captures() {
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Some(dump) = &cap.dump else { continue };
		let Ok((list, _)) = cc_gpu::from_trace::draw_list(&cap) else { continue };
		let casting = cc_gpu::shadow::casting_lights(&list);
		// the dump's casting lights in the list's order (from_trace keeps the dump's node order)
		let nodes: Vec<&cc_gpu::trace::Node> = dump.nodes.iter().filter(|n| n.light.is_some() && n.shown && n.cast_shadow && matches!(n.kind.as_str(), "DirectionalLight" | "PointLight" | "SpotLight") && n.light.as_ref().unwrap().get("shadow").is_some()).collect();
		if nodes.len() != casting.len() {
			differ += 1;
			*why.entry(format!("casting lights {} in the list, {} in the dump", casting.len(), nodes.len())).or_default() += 1;
			continue;
		}
		for (c, node) in casting.iter().zip(nodes) {
			let Some(after) = cc_gpu::shadow_fit::after_shadows(&cap, node.id) else { continue };
			let mut bad = None;
			for (k, mine) in [("projection", c.cam.projection), ("view", c.cam.view), ("matrix", c.cam.matrix)] {
				if !close(&mine, &cc_gpu::trace::nums(after.get(k))) {
					bad = Some(k);
					break;
				}
			}
			let label = format!("{} {}", if c.fitted { "key" } else { node.kind.as_str() }, bad.unwrap_or(""));
			match bad {
				None => same += 1,
				Some(_) => {
					differ += 1;
					*why.entry(label).or_default() += 1;
					if std::env::var("CC_BIND_SHADOW_DEBUG").is_ok() {
						println!("  {doc}/{name} {} {:?}", node.kind, c.rec);
					}
				}
			}
		}
	}
	println!("bind-shadow cameras: {same} same, {differ} differ");
	for (k, n) in why {
		println!("  {k}: {n}");
	}
}

/// The pass on a list of its own, no corpus: a floor that receives and a block above it that casts, lit by the stage's
/// key (directional, fitted), a spot and a point light (six faces) that cast. The floor under the block is darker with
/// the pass than without it (CC_GPU_PASSES_OFF is the measure's switch; here the same list is drawn with the shadow
/// lights' `shadow` taken away), the floor far from the block is the same, and the pass's log names what it drew.
/// Prints the sign line `bind-shadow sign: ...`.
#[test]
fn pass_draws_shadows() {
	use cc_gpu::frame::*;
	let Ok(gpu) = cc_gpu::Gpu::headless() else { return };
	let info = gpu.info();
	let mut r = cc_gpu::device::GpuRenderer::new(gpu);
	let base = MaterialBase { opacity: 1.0, transparent: false, side: Side::Double, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: false, fog: false };
	let quad = |s: f32| Mesh { positions: vec![[-s, 0.0, s], [s, 0.0, s], [s, 0.0, -s], [-s, 0.0, -s]], normals: vec![[0.0, 1.0, 0.0]; 4], uvs: vec![], colors: vec![], indices: vec![0, 1, 2, 0, 2, 3], topology: Some(Topology::Triangles), groups: vec![] };
	let at = |x: f32, y: f32, z: f32| [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0];
	let item = |mesh: u32, transform: [f32; 16], cast: bool| Item { mesh: MeshId(mesh), transform, materials: vec![MaterialId(0)], pick: PickId(0), pick_sub: 0, visible: true, cast_shadow: cast, receive_shadow: true, outline: false, render_order: 0, layer: Layer::Both };
	let mut lights = vec![Light::Directional { color: [1.0; 3], intensity: 2.0, position: [0.0, 10.0, 0.01], target: [0.0; 3], shadow: Some(Shadow { map_size: 2048, bias: 0.0, normal_bias: 0.02, radius: 1.0, ortho: [-5.0, 5.0, 5.0, -5.0], near: 0.5, far: 500.0 }) }];
	lights.push(Light::Spot { color: [1.0; 3], intensity: 20.0, position: [3.0, 4.0, 0.0], target: [3.0, 0.0, 0.0], distance: 0.0, angle: 0.6, penumbra: 0.2, decay: 2.0, shadow: Some(Shadow { map_size: 1024, bias: -0.0004, normal_bias: 0.02, radius: 1.0, ortho: [-5.0, 5.0, 5.0, -5.0], near: 0.03, far: 40.0 }) });
	lights.push(Light::Point { color: [1.0; 3], intensity: 20.0, position: [-3.0, 3.0, 0.0], distance: 0.0, decay: 2.0, shadow: Some(Shadow { map_size: 512, bias: -0.0004, normal_bias: 0.02, radius: 1.0, ortho: [-5.0, 5.0, 5.0, -5.0], near: 0.03, far: 40.0 }) });
	let cam = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 12.0, 0.0, 1.0];
	let list = DrawList {
		meshes: vec![quad(8.0), quad(0.6)],
		textures: vec![],
		materials: vec![Material::Standard { base, color: [0.8, 0.8, 0.8], roughness: 1.0, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, normal_map: None, roughness_map: None, env_map_intensity: 1.0 }],
		items: vec![item(0, at(0.0, 0.0, 0.0), false), item(1, at(0.0, 1.0, 0.0), true), item(1, at(3.0, 1.0, 0.0), true), item(1, at(-3.0, 1.0, 0.0), true)],
		lights,
		camera: Camera { world: cam, projection: Projection::Perspective { fov_y_deg: 60.0, aspect: 2.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: false, shadows: ShadowKind::Pcf, background: Background::Color([0.0; 3]), environment: None, environment_intensity: 1.0, fog: None, samples: 1, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	};
	let target = Target { width: 256, height: 128 };
	let frame = cc_gpu::graph::draw(&mut r, &list, target).expect("the graph draws");
	let log = frame.log.iter().find(|(n, _)| *n == "shadow_maps").map(|(_, t)| t.clone()).unwrap_or_default();
	drop(frame);
	assert!(log.contains("3 lights, 8 faces"), "shadow_maps log: {log}");
	let on = r.render(&list, target, Output::Color).unwrap();
	let mut bare = list.clone();
	for l in bare.lights.iter_mut() {
		match l {
			Light::Directional { shadow, .. } | Light::Point { shadow, .. } | Light::Spot { shadow, .. } => *shadow = None,
			_ => {}
		}
	}
	let off = r.render(&bare, target, Output::Color).unwrap();
	// the camera looks straight down from 12 m over 2 x 1 of view: x maps to columns, -z to rows (top first)
	let px = |p: &Pixels, x: f32, z: f32| {
		let half_h = 12.0 * (30f32.to_radians()).tan();
		let (c, row) = (((x / (2.0 * half_h) + 0.5) * 256.0) as usize, ((z / half_h * 0.5 + 0.5) * 128.0) as usize);
		let i = (row * 256 + c) * 4;
		p.rgba[i] as i32 + p.rgba[i + 1] as i32 + p.rgba[i + 2] as i32
	};
	// beside each block, on the floor (the blocks hang at 1 m; each light's shadow falls straight under its block)
	let under = [(0.0, 0.0), (3.0, 0.0), (-3.0, 0.0)].map(|(x, z)| (px(&on, x + 0.0, z + 0.9), px(&off, x, z + 0.9)));
	let far = (px(&on, 6.0, 3.0), px(&off, 6.0, 3.0));
	println!("floor beside the blocks (on, off): {under:?}; far floor {far:?}; log: {log}");
	assert!((far.0 - far.1).abs() <= 3, "far floor changed: {far:?}");
	// the blocks hide the floor straight under them from this camera: the shadow is checked by an oblique ray instead
	let mut oblique = list.clone();
	oblique.camera.world = [1.0, 0.0, 0.0, 0.0, 0.0, 0.7071, -0.7071, 0.0, 0.0, 0.7071, 0.7071, 0.0, 0.0, 6.0, 6.0, 1.0];
	let mut oblique_off = bare.clone();
	oblique_off.camera.world = oblique.camera.world;
	let a = r.render(&oblique, target, Output::Color).unwrap();
	let b = r.render(&oblique_off, target, Output::Color).unwrap();
	let darker = a.rgba.chunks(4).zip(b.rgba.chunks(4)).filter(|(p, q)| (p[0] as i32 + p[1] as i32 + p[2] as i32) + 6 < (q[0] as i32 + q[1] as i32 + q[2] as i32)).count();
	let lighter = a.rgba.chunks(4).zip(b.rgba.chunks(4)).filter(|(p, q)| (p[0] as i32 + p[1] as i32 + p[2] as i32) > (q[0] as i32 + q[1] as i32 + q[2] as i32) + 6).count();
	println!("oblique view: {darker} pixels darker with the pass, {lighter} lighter");
	if let Some(dir) = std::env::var_os("CC_BIND_SHADOW_OUT").map(std::path::PathBuf::from) {
		std::fs::create_dir_all(&dir).unwrap();
		std::fs::write(dir.join("pass-on.png"), cc_gpu::png::encode_rgba(a.width, a.height, &a.rgba)).unwrap();
		std::fs::write(dir.join("pass-off.png"), cc_gpu::png::encode_rgba(b.width, b.height, &b.rgba)).unwrap();
	}
	assert!(darker > 200, "no shadow drawn ({darker} pixels darker)");
	assert_eq!(lighter, 0, "a shadow can only darken");
	println!("bind-shadow sign: shadow_maps drew {log} on {} {}", info.backend, info.name);
	// receiveShadow false (three's `receiveShadow` uniform of the object): the floor takes no shadow, the maps are
	// still drawn. The device writes the flag `object.flags.y` (port/bind-shadow.md, dev-shadow: a device.rs need until
	// it does, so the check runs only when CC_BIND_SHADOW_RECEIVE is set)
	if std::env::var_os("CC_BIND_SHADOW_RECEIVE").is_some() {
		let mut deaf = oblique.clone();
		deaf.items[0].receive_shadow = false;
		let c = r.render(&deaf, target, Output::Color).unwrap();
		let shadowed = c.rgba.chunks(4).zip(b.rgba.chunks(4)).filter(|(p, q)| (p[0] as i32 + p[1] as i32 + p[2] as i32) + 6 < (q[0] as i32 + q[1] as i32 + q[2] as i32)).count();
		println!("receiveShadow false: {shadowed} pixels darker than without shadows");
		assert!(shadowed < darker / 10, "a floor with receiveShadow false is shadowed ({shadowed} of {darker} pixels)");
		println!("dev-shadow sign: receiveShadow false kept {darker} shadowed pixels lit");
	}
}
