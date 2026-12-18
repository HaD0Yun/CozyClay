//! Lane bind-stage (port/bind-stage.md): program slots 0..2 of graph/programs.rs drawn by this machine's device.
//!   cargo test -j 2 -p cc-gpu --test bind-stage -- --nocapture
//! The recorded frames with the stage set's programs and patterns bound (`stage_set::bind_capture`):
//!   CC_PICTURE_JS=<picture corpus>/js-mac-b CC_BIND_STAGE_OUT=<dir> cargo test -j 2 --release -p cc-gpu --test bind-stage frames -- --nocapture
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::*;
use cc_gpu::stage_set;
use cc_gpu::Gpu;

const IDENT: Mat4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// A camera 2 m over the stage looking down the -z axis at 30 degrees, the key light above, `materials[0]` on the
/// 500 m deck (and on a 1 m cube at the origin when `cube`).
fn scene(material: Material, extra_material: Option<Material>, textures: Vec<Texture>) -> DrawList {
	let fl = stage_set::floor_matrix(0.0).map(|x| x as f32);
	let mut meshes = vec![stage_set::plane_geometry(stage_set::STAGE_SIZE)];
	let mut materials = vec![material];
	let item = |mesh: u32, mat: u32, transform: Mat4, pick: u32| Item { mesh: MeshId(mesh), transform, materials: vec![MaterialId(mat)], pick: PickId(pick), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: true, outline: false, render_order: 0, layer: Layer::Both };
	let mut items = vec![item(0, 0, fl, 1)];
	if let Some(m) = extra_material {
		// a 1 m upright square facing the camera
		meshes.push(Mesh { positions: vec![[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], [0.5, 1.0, 0.0], [-0.5, 1.0, 0.0]], normals: vec![[0.0, 0.0, 1.0]; 4], uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], indices: vec![0, 1, 2, 0, 2, 3], topology: Some(Topology::Triangles), ..Default::default() });
		materials.push(m);
		let mut t = IDENT;
		t[14] = -1.0;
		items.push(item(1, 1, t, 2));
	}
	let (c, s) = (30f32.to_radians().cos(), 30f32.to_radians().sin());
	DrawList {
		meshes,
		textures,
		materials,
		items,
		lights: vec![Light::Ambient { color: [1.0; 3], intensity: 0.5 }, Light::Directional { color: [1.0; 3], intensity: 1.5, position: [6.0, 9.0, 4.0], target: [0.0; 3], shadow: None }],
		camera: Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, c, -s, 0.0, 0.0, s, c, 0.0, 0.0, 2.0, 2.0, 1.0], projection: Projection::Perspective { fov_y_deg: 55.0, aspect: 1.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::AgX, exposure: 1.0, srgb_output: true, shadows: ShadowKind::Off, background: Background::Color([0.1, 0.1, 0.12]), environment: None, environment_intensity: 0.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	}
}

fn plain_deck(light: bool) -> Material {
	let d = stage_set::deck(light);
	Material::Physical { base: MaterialBase { opacity: 1.0, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: Some((1.0, 1.0)), tone_mapped: true, fog: true }, color: d.color.map(|x| x as f32), roughness: 1.0, metalness: 0.0, emissive: d.emissive.map(|x| x as f32), emissive_intensity: d.emissive_intensity as f32, flat_shading: false, map: None, clearcoat: 0.0, clearcoat_roughness: 0.0, transmission: 0.0, thickness: 0.0, ior: 1.5, sheen: 0.0, sheen_color: [0.0; 3] }
}

fn draw(r: &mut GpuRenderer, l: &DrawList) -> Pixels {
	let px = cc_gpu::graph::render_color(r, l, Target { width: 256, height: 256 }).expect("render");
	assert!(r.skipped.is_empty(), "skipped {:?}", r.skipped);
	px
}

/// Pixels whose largest channel differs by more than 8, and the mean signed luma difference a - b.
fn differ(a: &Pixels, b: &Pixels) -> (usize, f64) {
	let mut n = 0;
	let mut sum = 0.0;
	for (p, q) in a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)) {
		if (0..3).any(|i| (p[i] as i32 - q[i] as i32).abs() > 8) {
			n += 1;
		}
		sum += (p[0] as f64 + p[1] as f64 + p[2] as f64 - q[0] as f64 - q[1] as f64 - q[2] as f64) / 3.0;
	}
	(n, sum / (a.width * a.height) as f64)
}

#[test]
fn slots() {
	let Ok(gpu) = Gpu::headless() else {
		println!("no GPU: skipped");
		return;
	};
	let mut r = GpuRenderer::new(gpu);
	let mut fails = vec![];
	// slot 0: the deck program against the same Physical material without its lines: darker pixels where the lines
	// fall, the rest the same
	for light in [false, true] {
		let a = draw(&mut r, &scene(stage_set::deck_material(light), None, vec![]));
		let b = draw(&mut r, &scene(plain_deck(light), None, vec![]));
		let (n, mean) = differ(&a, &b);
		println!("slot 0 deck ({}): {n} pixels differ from the plain deck, mean luma {mean:.3}", if light { "light" } else { "dark" });
		if !(n > 500 && n < 256 * 256 / 2 && mean < 0.0) {
			fails.push(format!("deck {light}: {n} {mean}"));
		}
		if std::env::var("CC_BIND_STAGE_PNG").is_ok() {
			std::fs::write(format!("/tmp/bind-stage-deck-{light}.png"), cc_gpu::png::encode_rgba(a.width, a.height, &a.rgba)).unwrap();
		}
	}
	// slot 1: the grid view's plane over the background: lines where the grid is, background elsewhere
	let g = scene(stage_set::grid_material(false), None, vec![]);
	let a = draw(&mut r, &g);
	let bg = {
		let mut l = g.clone();
		l.items.clear();
		draw(&mut r, &l)
	};
	let (n, _) = differ(&a, &bg);
	println!("slot 1 grid floor: {n} pixels drawn over the background");
	if !(n > 200 && n < 256 * 256 / 2) {
		fails.push(format!("grid {n}"));
	}
	// slot 2: a brick wall (material-textures.js) against the same material without its pattern
	let look = cc_doc::json::parse(r##"{"material":"brick","color":"#b55a3c","size":[1,1,0.1]}"##).unwrap();
	let m = cc_gpu::material_look::look_mat(&cc_gpu::material_look::LookInput::from(&look), None);
	let p = m.pattern.clone().expect("brick has a pattern");
	let lit = cc_gpu::material_look::material_of(&m);
	let tile = cc_gpu::material_look::pattern_texture(p.pattern).unwrap();
	let patterned = stage_set::pattern_material(&lit, &p, TextureId(0)).unwrap();
	let a = draw(&mut r, &scene(stage_set::deck_material(false), Some(patterned), vec![tile.clone()]));
	let b = draw(&mut r, &scene(stage_set::deck_material(false), Some(lit), vec![tile]));
	let (n, mean) = differ(&a, &b);
	println!("slot 2 pattern (brick): {n} pixels differ from the plain material, mean luma {mean:.3}");
	if n < 300 {
		fails.push(format!("pattern {n}"));
	}
	assert!(fails.is_empty(), "{fails:?}");
}

/// The recorded frames drawn with the stage set's programs and patterns bound, written as picture-oracle writes them
/// (`<out>/<doc>/<name>.png`) for tools/oracle/picture/compare.mjs.
#[test]
fn frames() {
	let (Ok(run), Ok(out)) = (std::env::var("CC_PICTURE_JS"), std::env::var("CC_BIND_STAGE_OUT")) else { return };
	let (run, out) = (std::path::PathBuf::from(run), std::path::PathBuf::from(out));
	let corpus = run.parent().unwrap().to_path_buf();
	let mut r = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let (mut drawn, mut failed, mut decks, mut patterns, mut frames_with) = (0, 0, 0, 0, 0);
	let mut docs: std::collections::HashMap<String, Option<cc_doc::json::Value>> = Default::default();
	let t0 = std::time::Instant::now();
	for (doc, name) in cc_gpu::trace::captures(&run) {
		let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(u32, u32), String> {
			let cap = cc_gpu::trace::Capture::load(&run, &doc, &name)?;
			let (mut list, extra) = cc_gpu::from_trace::draw_list(&cap)?;
			let document = docs.entry(doc.clone()).or_insert_with(|| cap.document(&corpus).ok()).clone();
			let bound = stage_set::bind_capture(&cap, document.as_ref(), &mut list, &extra);
			let target = cap.dump.as_ref().and_then(|d| d.target.as_ref()).map(|t| Target { width: t.num("width").unwrap_or(1920.0) as u32, height: t.num("height").unwrap_or(1080.0) as u32 }).unwrap_or(Target { width: 1920, height: 1080 });
			let output = match cap.pass.as_deref() {
				Some("depth") => Output::Depth,
				Some("normal") => Output::Normal,
				_ => Output::Color,
			};
			let px = r.render(&list, target, output).map_err(|e| e.0)?;
			std::fs::create_dir_all(out.join(&doc)).map_err(|e| e.to_string())?;
			std::fs::write(out.join(&doc).join(format!("{name}.png")), cc_gpu::png::encode_rgba(px.width, px.height, &px.rgba)).map_err(|e| e.to_string())?;
			Ok(bound)
		}));
		match res {
			Ok(Ok((d, p))) => {
				drawn += 1;
				decks += d;
				patterns += p;
				if d + p > 0 {
					frames_with += 1;
				}
				println!("{doc}/{name} drawn (stage-set deck {d}, pattern {p})");
			}
			Ok(Err(e)) => {
				failed += 1;
				println!("{doc}/{name} not drawn: {e}");
			}
			Err(_) => {
				failed += 1;
				println!("{doc}/{name} not drawn: panicked");
			}
		}
	}
	println!("bind-stage frames: {drawn} drawn, {failed} not; {frames_with} drawn frames bound the stage set (deck materials {decks}, pattern materials {patterns}); {:.1} s", t0.elapsed().as_secs_f64());
}
