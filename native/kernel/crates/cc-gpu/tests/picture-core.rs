//! Lane picture-core on a draw list of its own (no corpus): the draw loop, the three outputs, a range into a raw
//! sink, pick, overlays. `cargo test -j 2 -p cc-gpu --test picture-core -- --nocapture` prints the lane's sign line
//! `picture-core sign: GpuRenderer ...` when the renderer drew.
use cc_gpu::capture::{normalize_frame_range, RawSink};
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::*;
use cc_gpu::Gpu;

fn base() -> MaterialBase {
	MaterialBase { opacity: 1.0, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: true }
}

/// A unit quad facing +z at the origin, red, seen from z = 3.
fn quad_list(background: Background) -> DrawList {
	let mesh = Mesh {
		positions: vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]],
		normals: vec![[0.0, 0.0, 1.0]; 4],
		uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
		indices: vec![0, 1, 2, 0, 2, 3],
		topology: Some(Topology::Triangles),
		..Default::default()
	};
	DrawList {
		meshes: vec![mesh],
		textures: vec![],
		materials: vec![Material::Basic { base: base(), color: [1.0, 0.0, 0.0], map: None }],
		items: vec![Item { mesh: MeshId(0), transform: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], materials: vec![MaterialId(0)], pick: PickId(7), pick_sub: 2, visible: true, cast_shadow: false, receive_shadow: false, outline: true, render_order: 0, layer: Layer::Both }],
		lights: vec![],
		camera: Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 3.0, 1.0], projection: Projection::Perspective { fov_y_deg: 45.0, aspect: 1.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: true, shadows: ShadowKind::Off, background, environment: None, environment_intensity: 1.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	}
}

fn px(p: &Pixels, x: u32, y: u32) -> [u8; 4] {
	let i = ((y * p.width + x) * 4) as usize;
	[p.rgba[i], p.rgba[i + 1], p.rgba[i + 2], p.rgba[i + 3]]
}

struct Frames(u32);
impl FrameSource for Frames {
	fn frame(&mut self, frame: u32) -> Result<DrawList, GpuError> {
		self.0 += 1;
		let mut l = quad_list(Background::Color([0.0, 0.0, 0.2]));
		l.items[0].transform[12] = frame as f32 * 0.1;
		Ok(l)
	}
}

#[test]
fn picture_core_draw_loop() {
	let Ok(gpu) = Gpu::headless() else {
		eprintln!("picture-core: skipped (no GPU)");
		return;
	};
	let info = gpu.info();
	let mut r = GpuRenderer::new(gpu);
	let t = Target { width: 64, height: 64 };

	// colour: the canvas-like target, sRGB encoded in the material; the clear is the background in the output space
	let c = r.render(&quad_list(Background::Color([0.0, 0.0, 0.2])), t, Output::Color).expect("colour");
	assert_eq!(px(&c, 32, 32), [255, 0, 0, 255], "the quad's centre");
	let bg = (cc_gpu::passes::linear_to_srgb_js(0.2) * 255.0).round() as u8;
	assert_eq!(px(&c, 1, 1), [0, 0, bg, 255], "the background");

	// normal: (0, 0, 1) in view space as (0.5, 0.5, 1) linear, stored through the sRGB target
	let n = r.render(&quad_list(Background::Color([0.0, 0.0, 0.0])), t, Output::Normal).expect("normal");
	let half = (cc_gpu::output::srgb_encode(0.5) * 255.0).round() as i32;
	let p = px(&n, 32, 32);
	assert!((p[0] as i32 - half).abs() <= 1 && (p[1] as i32 - half).abs() <= 1 && p[2] == 255, "normal pass {p:?}");

	// depth: the plate of the precise pass; the sky is black, the quad grey
	let d = r.render(&quad_list(Background::Color([0.5, 0.5, 0.5])), t, Output::Depth).expect("depth");
	assert_eq!(px(&d, 1, 1)[0], 0, "the depth plate's sky");
	assert!(px(&d, 32, 32)[0] > 0, "the depth plate's quad");
	let d2 = r.render(&quad_list(Background::Color([0.5, 0.5, 0.5])), t, Output::Depth).expect("depth again");
	assert_eq!(d.rgba, d2.rgba, "the same plate twice");

	// a see-through quad is a veil in the depth plate: its grey mixed with the sky's by its cover
	let mut glass = quad_list(Background::Color([0.5, 0.5, 0.5]));
	if let Material::Basic { base, .. } = &mut glass.materials[0] {
		base.transparent = true;
		base.opacity = 0.5;
	}
	let g = r.render(&glass, t, Output::Depth).expect("veiled depth");
	assert!(px(&g, 32, 32)[0] > 0 && px(&g, 32, 32)[0] < px(&d, 32, 32)[0], "veil {:?} under solid {:?}", px(&g, 32, 32), px(&d, 32, 32));

	// a range of three frames into a raw sink, in order, rows top down
	let mut sink = RawSink::new(Vec::new());
	let mut source = Frames(0);
	let report = r.render_range(&mut source, 0, 2, 24.0, t, &mut sink).expect("range");
	assert_eq!(report.frames, 3);
	assert_eq!(sink.out.len(), 3 * 64 * 64 * 4);
	assert_eq!(sink.encoder_input_args().join(" "), "-f rawvideo -pix_fmt rgba -s 64x64 -r 24 -i -");

	// pick: the quad's id under the centre, nothing in the corner
	let hit = r.pick(&quad_list(Background::None), t, 32, 32).expect("pick").expect("a hit");
	assert_eq!((hit.id, hit.sub), (PickId(7), 2));
	assert!((hit.depth - 3.0).abs() < 1e-3, "pick depth {}", hit.depth);
	assert!(r.pick(&quad_list(Background::None), t, 0, 0).expect("pick").is_none());

	// an overlay line over the picture, never tone mapped
	let mut l = quad_list(Background::Color([0.0, 0.0, 0.0]));
	l.overlays.push(Overlay::Lines { space: Space::Screen, points: vec![[0.0, 4.5, 0.0], [64.0, 4.5, 0.0]], color: [0.0, 1.0, 0.0, 1.0], width_px: 3.0, depth_test: false, pick: PickId(0) });
	let o = r.render(&l, t, Output::Color).expect("overlay");
	assert_eq!(px(&o, 10, 4), [0, 255, 0, 255]);

	println!("picture-core sign: GpuRenderer drew colour, normal, depth plate, a 3-frame range, pick and overlay on {} {}", info.backend, info.name);
}

/// The shader interface for the lit lanes: a stand-in `lit_fragment` that reads group 2 (colour) and group 3 (the
/// ambient light) compiles, binds and draws. The device puts env_light, transmission and the surface look in front of
/// every lit program, and they call the lit program's helpers (`by_inverse_view`, `PhysicalMaterial`, ...), so the
/// stand-in goes in beside `lit::WGSL` with that program's own `lit_fragment` renamed out of the way.
#[test]
fn picture_core_lit_interface() {
	let Ok(gpu) = Gpu::headless() else { return };
	let mut r = GpuRenderer::new(gpu);
	assert_eq!(cc_gpu::lit::WGSL.matches("fn lit_fragment(").count(), 1, "lit::WGSL defines lit_fragment once");
	let helpers = cc_gpu::lit::WGSL.replace("fn lit_fragment(", "fn lit_fragment_of_lit_wgsl(");
	r.lit_source = Some(format!("{helpers}\nfn lit_fragment(v: VsOut, front: bool) -> vec4<f32> {{ let a = light_info.ambient.rgb; let n = arrayLength(&lights); let s = shadows[0].params.x; return vec4(material.p[0].rgb * a + vec3(f32(n) * 0.0 + s * 0.0), material.p[0].a); }}"));
	let mut l = quad_list(Background::Color([0.0, 0.0, 0.0]));
	l.materials = vec![Material::Standard { base: base(), color: [1.0, 0.5, 0.0], roughness: 1.0, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, normal_map: None, roughness_map: None, env_map_intensity: 1.0 }];
	l.lights = vec![Light::Ambient { color: [1.0, 1.0, 1.0], intensity: 1.0 }, Light::Directional { color: [1.0; 3], intensity: 2.0, position: [0.0, 5.0, 5.0], target: [0.0; 3], shadow: None }];
	let c = r.render(&l, Target { width: 32, height: 32 }, Output::Color).expect("lit stand-in");
	let half = (cc_gpu::output::srgb_encode(0.5) * 255.0).round() as u8;
	assert_eq!(px(&c, 16, 16), [255, half, 0, 255]);
	assert!(r.skipped.is_empty(), "{:?}", r.skipped);
}

#[test]
fn picture_core_refusals() {
	assert_eq!(normalize_frame_range(1.4, 2.6), Ok((1, 3, 3)));
	assert_eq!(normalize_frame_range(-0.4, 3.0).map(|r| r.2), Ok(4));
	assert_eq!(normalize_frame_range(5.0, 4.0), Err("Offscreen export needs an inclusive non-negative range, got 5..4".into()));
	assert_eq!(normalize_frame_range(f64::NAN, 1.0), Err("Offscreen export needs an inclusive non-negative range of finite frames".into()));
	assert_eq!(cc_gpu::passes::pass_file_name("depth").as_deref(), Ok("blocking-frame-depth.png"));
	assert_eq!(cc_gpu::passes::pass_file_name("x"), Err("Unknown render pass: x".into()));
}

/// With `CC_PICTURE_CORPUS` and `CC_PICTURE_JS` set: every pass capture of the JS run converted and drawn, the time of
/// each step per frame (load, convert, draw and read back, the depth plate inside the draw), no file written.
#[test]
fn picture_core_pass_times() {
	let Some(inputs) = cc_gpu::cases::Inputs::from_env() else {
		eprintln!("picture-core times: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let Ok(gpu) = Gpu::headless() else { return };
	let mut r = GpuRenderer::new(gpu);
	let (mut load, mut convert, mut depth, mut normal) = (vec![], vec![], vec![], vec![]);
	for (doc, name) in inputs.captures().into_iter().filter(|(_, n)| n.starts_with("pass-")) {
		let t = std::time::Instant::now();
		let cap = inputs.capture(&doc, &name).expect("capture");
		load.push(t.elapsed().as_secs_f64() * 1e3);
		let t = std::time::Instant::now();
		let (list, _) = cc_gpu::from_trace::draw_list(&cap).expect("list");
		convert.push(t.elapsed().as_secs_f64() * 1e3);
		let target = Target { width: 1920, height: 1080 };
		let t = std::time::Instant::now();
		let out = if name.starts_with("pass-depth") { Output::Depth } else { Output::Normal };
		r.render(&list, target, out).expect("render");
		let ms = t.elapsed().as_secs_f64() * 1e3;
		if out == Output::Depth { depth.push(ms) } else { normal.push(ms) }
	}
	let med = |v: &mut Vec<f64>| {
		v.sort_by(|a, b| a.partial_cmp(b).unwrap());
		if v.is_empty() { 0.0 } else { v[v.len() / 2] }
	};
	let (nd, nn) = (depth.len(), normal.len());
	println!("picture-core times: {} pass captures; median ms: load {:.1}, convert {:.1}, depth draw + plate {:.1} ({nd}), normal draw {:.1} ({nn})", nd + nn, med(&mut load), med(&mut convert), med(&mut depth), med(&mut normal));
}

// Odd dimensions force both a padded row and an unpaired centre row. Move
// the overlay as well as the mesh so a mix-up of adjacent lists is visible.
struct Sequence(Option<u32>);
impl FrameSource for Sequence {
	fn frame(&mut self, frame: u32) -> Result<DrawList, GpuError> {
		if self.0 == Some(frame) {
			return Err(GpuError(format!("source {frame}")));
		}
		let mut list = Frames(0).frame(frame)?;
		let y = 3.5 + (frame % 7) as f32 * 3.0;
		list.overlays.push(Overlay::Lines { space: Space::Screen, points: vec![[1.0, y, 0.0], [30.0, y, 0.0]], color: [0.0, 1.0, 0.0, 1.0], width_px: 2.0, depth_test: false, pick: PickId(0) });
		Ok(list)
	}
}

#[test]
fn video_matches_stills_and_keeps_frame_order_on_failure() {
	let Ok(gpu) = Gpu::headless() else {
		eprintln!("picture-core: skipped video (no GPU)");
		return;
	};
	let mut r = GpuRenderer::new(gpu);
	let t = Target { width: 65, height: 39 };
	let mut src = Sequence(None);
	let mut expected = Vec::new();
	for frame in 3..=9 {
		let list = src.frame(frame).unwrap();
		let still = r.render(&list, t, Output::Color).unwrap();
		assert_eq!(px(&still, 10, 3 + (frame % 7) * 3), [0, 255, 0, 255]);
		expected.extend(still.rgba);
	}
	let bytes = (t.width * t.height * 4) as usize;
	for last in [3, 4, 9] {
		let mut sink = RawSink::new(Vec::new());
		let report = r.render_range(&mut src, 3, last, 24.0, t, &mut sink).unwrap();
		assert_eq!(report.frames, last - 2);
		assert!(report.draw_ms >= report.read_ms);
		assert_eq!(sink.out, expected[..bytes * report.frames as usize]);
	}
	let mut partial = RawSink::new(Vec::new());
	let error = r.render_range(&mut Sequence(Some(5)), 3, 9, 24.0, t, &mut partial).unwrap_err();
	assert_eq!(error.0, "source 5");
	assert_eq!(partial.out, expected[..2 * bytes]);

	// A failed encoder can leave a copy in flight. Dropping it must not
	// affect the next export on the same device.
	let mut limited = vec![0; bytes];
	let mut full = RawSink::new(limited.as_mut_slice());
	assert!(r.render_range(&mut src, 3, 9, 24.0, t, &mut full).is_err());
	assert_eq!(limited, expected[..bytes]);
	let mut recovered = RawSink::new(Vec::new());
	r.render_range(&mut src, 3, 9, 24.0, t, &mut recovered).unwrap();
	assert_eq!(recovered.out, expected);
	eprintln!("picture-core video: 1, 2, 7, partial and resumed frames match");
}

#[test]
fn temporary_pictures_recycle_only_after_the_last_reader() {
	let Ok(gpu) = Gpu::headless() else {
		eprintln!("picture reuse skipped: no adapter");
		return;
	};
	let mut r = GpuRenderer::new(gpu);
	let t = Target { width: 65, height: 39 };
	let dark = quad_list(Background::Color([0.0; 3]));
	let light = quad_list(Background::Color([1.0; 3]));
	let read = |r: &GpuRenderer, tex: &wgpu::Texture| r.gpu.read_rgba(tex, t.width, t.height);
	let first = r.picture(&dark, t).unwrap();
	let expected = read(&r, &first);
	let reader = first.clone();
	drop(first);
	let other = r.picture(&light, t).unwrap();
	assert_ne!(*reader, *other);
	assert_ne!(read(&r, &other), expected);
	assert_eq!(read(&r, &reader), expected);
	let id = (*reader).clone();
	drop(reader);
	let reused = r.picture(&light, t).unwrap();
	assert_eq!(*reused, id);
	assert_eq!(read(&r, &reused), read(&r, &other));
	drop((other, reused));

	// Owned attachments, a data pass and a late reader all remain valid
	// across a resize, recycling and retirement of unused targets.
	let owned = r.color_texture(&dark, t).unwrap();
	let frame = cc_gpu::graph::draw(&mut r, &dark, t).unwrap();
	let (normal, _) = r.pass_texture(&dark, t, Output::Normal, None).unwrap();
	let normals = read(&r, &normal);
	let late = r.picture(&dark, t).unwrap();
	for size in [t, Target { width: 33, height: 23 }, t, t, t] {
		let _picture = r.picture(&light, size).unwrap();
	}
	for texture in [&owned, frame.picture().unwrap(), &late] {
		assert_eq!(read(&r, texture), expected);
	}
	assert_eq!(read(&r, &normal), normals);
	owned.destroy();
	normal.destroy();
	let final_frame = r.picture(&dark, t).unwrap();
	assert_eq!(read(&r, &final_frame), expected);
	eprintln!("picture reuse matched on {}", r.gpu.info().name);
}
