//! Lane picture-light on its own: the kinds of difference of each module check (with the corpus), the shadow WGSL
//! compiled into a lit program, and a few fixed values of the JS.
//!   cd native/kernel && CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> cargo test -j 2 -p cc-gpu --test picture-light -- --nocapture
use cc_gpu::cases::Inputs;
use cc_gpu::measure::CaseResult;
use std::collections::BTreeMap;

/// A difference's kind: its text with the case's numbers and ids taken out.
fn kind_of(why: &str) -> String {
	let mut out = String::new();
	let mut last_digit = false;
	for c in why.chars() {
		if c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' && last_digit {
			if !last_digit {
				out.push('#');
			}
			last_digit = true;
		} else {
			last_digit = false;
			out.push(c);
		}
	}
	out.chars().take(110).collect()
}

fn census(name: &str, results: &[CaseResult]) {
	let mut kinds: BTreeMap<String, (usize, String)> = BTreeMap::new();
	for r in results {
		if let Some(w) = &r.differs {
			let e = kinds.entry(kind_of(w)).or_insert((0, r.case.clone()));
			e.0 += 1;
		}
	}
	let same = results.iter().filter(|r| r.differs.is_none()).count();
	println!("{name}: {same} of {} cases the same; kinds of difference:", results.len());
	let mut v: Vec<_> = kinds.into_iter().collect();
	v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
	for (k, (n, example)) in v {
		println!("  {n:6}  {k}   (e.g. {example})");
	}
}

#[test]
fn kinds_of_difference() {
	let Some(inputs) = Inputs::from_env() else {
		eprintln!("picture-light: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let only = std::env::var("CC_LIGHT_ONLY").unwrap_or_default();
	type Check = fn(&Inputs) -> Vec<CaseResult>;
	let checks: [(&str, Check); 5] = [("lights", cc_gpu::lights::check), ("shadow_fit", cc_gpu::shadow_fit::check), ("stage_set", cc_gpu::stage_set::check), ("hdr", cc_gpu::hdr::check), ("shadow", cc_gpu::shadow::check)];
	for (name, check) in checks {
		if !only.is_empty() && !only.split(',').any(|o| o == name) {
			continue;
		}
		let t = std::time::Instant::now();
		let r = check(&inputs);
		census(name, &r);
		println!("  ({name}: {:.1} s)", t.elapsed().as_secs_f64());
	}
}

#[test]
fn fixed_values_of_the_js() {
	use cc_gpu::lights::*;
	// keyLightColor(0) is the cool end, getStyle's rgb() string
	assert_eq!(key_light_color(Some(0.0)), "rgb(232,240,255)");
	assert_eq!(key_light_color(Some(0.5)), "#ffffff");
	// hazeRange(0) is the far horizon
	assert_eq!(haze_range(0.0), (55.0, 95.0));
	// flicker 0 is steady
	assert_eq!(flicker_at("light-1", 12.0, Some(&cc_doc::json::Value::Num(0.0)), 24.0), 1.0);
	// toFixed ties go away from zero
	assert_eq!(to_fixed(0.0625, 3), 0.063);
	assert_eq!(to_fixed(-0.0625, 3), -0.063);
	// three's half floats: 1 is 0x3c00, and a JS float read as half bits is its int32
	assert_eq!(cc_gpu::hdr::to_half(1.0), 0x3c00);
	assert_eq!(cc_gpu::hdr::from_half(0x3c00 as f64), 1.0);
	assert_eq!(cc_gpu::hdr::from_half(1.0), 2f64.powi(-24));
}

/// One capture's key-shadow fit printed beside the record (CC_LIGHT_DEBUG=<doc>/<name>).
#[test]
fn debug_fit() {
	let (Some(inputs), Ok(which)) = (Inputs::from_env(), std::env::var("CC_LIGHT_DEBUG")) else { return };
	let (doc, name) = which.split_once('/').unwrap();
	let cap = inputs.capture(doc, name).unwrap();
	let dump = cap.dump.as_ref().unwrap();
	let fit = cc_gpu::shadow_fit::fit_dump(&cap, dump).unwrap();
	println!("fit {} {} {} {} {} {} view {:?}", fit.left, fit.right, fit.top, fit.bottom, fit.near, fit.far, fit.view);
	let key = cc_gpu::shadow_fit::key_light_node(dump).unwrap();
	println!("after {:?}", cc_gpu::shadow_fit::after_shadows(&cap, key.id).map(|v| v.to_json()));
	for c in cc_gpu::shadow_fit::dump_casters(&cap, dump) {
		println!("caster {:?} {} {}", c.centre, c.radius, c.layers);
	}
}

/// The shadow lookup (shadow::WGSL, included by the device in every lit program) and the stage set's shader pieces
/// compile into a lit program and draw: a stand-in `lit_fragment` calls every lookup (a 1 x 1 cleared map: lit).
#[test]
fn picture_light_shadow_wgsl() {
	use cc_gpu::frame::*;
	let Ok(gpu) = cc_gpu::Gpu::headless() else { return };
	let info = gpu.info();
	let mut r = cc_gpu::device::GpuRenderer::new(gpu);
	let lit = format!(
		"{}{}{}",
		cc_gpu::stage_set::DECK_GRID_WGSL,
		cc_gpu::stage_set::GRID_FLOOR_WGSL,
		r#"
fn lit_fragment(v: VsOut, front: bool) -> vec4<f32> {
	let c = shadow_coord(0, v.world_position, vec3(0.0, 1.0, 0.0));
	let a = get_shadow(0, vec2(1.0), 1.0, 0.0, 1.0, c, v.clip.xy, false);
	let b = get_shadow(0, vec2(1.0), 1.0, 0.0, 4.0, c, v.clip.xy, true);
	let d = get_shadow_basic(0, 1.0, 0.0, c, false);
	let e = get_shadow_vsm(1.0, 0.0, c, vec2(1.0, 0.0), false);
	let p = get_point_shadow(0, vec2(1.0), 0.0, 0.0, 1.0, vec4(0.0, 0.0, -1.0, 0.0), 0.5, 500.0, v.clip.xy, false);
	let g = deck_grid(vec3(1.0), v.world_position.xz, vec2(0.0));
	let h = grid_floor(vec3(0.0), vec3(0.0), vec3(0.0), vec3(0.0), 120.0, v.world_position, frame.camera_position.xyz);
	let k = min(min(a, b), min(min(d, e), p)) * g.x + h.w * 0.0;
	return vec4(material.p[0].rgb * k, 1.0);
}
"#
	);
	r.lit_source = Some(lit);
	let base = MaterialBase { opacity: 1.0, transparent: false, side: Side::Double, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: false, fog: false };
	let mesh = Mesh { positions: vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]], normals: vec![[0.0, 0.0, 1.0]; 4], uvs: vec![], colors: vec![], indices: vec![0, 1, 2, 0, 2, 3], topology: Some(Topology::Triangles), groups: vec![] };
	let ident = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
	let cam = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 3.0, 1.0];
	let list = DrawList {
		meshes: vec![mesh],
		textures: vec![],
		materials: vec![Material::Standard { base, color: [1.0, 1.0, 1.0], roughness: 1.0, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, normal_map: None, roughness_map: None, env_map_intensity: 1.0 }],
		items: vec![Item { mesh: MeshId(0), transform: ident, materials: vec![MaterialId(0)], pick: PickId(0), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: true, outline: false, render_order: 0, layer: Layer::Both }],
		lights: cc_gpu::lights::stage_lights(&cc_doc::json::Value::Null),
		camera: Camera { world: cam, projection: Projection::Perspective { fov_y_deg: 60.0, aspect: 1.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: false, shadows: ShadowKind::Pcf, background: Background::Color([0.0; 3]), environment: None, environment_intensity: 1.0, fog: None, samples: 1, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
	};
	let px = r.render(&list, Target { width: 16, height: 16 }, Output::Color).expect("lit program with the shadow lookup");
	let at = (8 * 16 + 8) * 4;
	// the stand-in map is cleared to the far plane: every lookup answers lit (1), the quad white
	assert_eq!(&px.rgba[at..at + 4], &[255, 255, 255, 255]);
	println!("picture-light sign: shadow lookup compiled and drew on {} {}", info.backend, info.name);
}
