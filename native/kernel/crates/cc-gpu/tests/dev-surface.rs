//! Lane dev-surface (PORT-BIND.md, the device's surface): the pattern tile's mips and anisotropy, a lit page
//! program's sheen roughness, and the studio room a material reflects on a bare stage (material-look.js
//! `reflectWhenBare`, three's `PMREMGenerator.fromScene( new RoomEnvironment(), 0.04 )`).
//!
//! Lane tests (no corpus). The corpus measure is the picture measure of PORT-BIND.md (690 stills against the JS),
//! run by `tools/oracle/bind/video-frames.mjs` and `tools/oracle/picture/compare.mjs`.
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::*;
use cc_gpu::Gpu;

fn base() -> MaterialBase {
	MaterialBase { opacity: 1.0, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: false }
}

fn quad(half: f32) -> Mesh {
	let p = [[-half, -half, 0.0], [half, -half, 0.0], [half, half, 0.0], [-half, half, 0.0]];
	Mesh { positions: p.to_vec(), normals: vec![[0.0, 0.0, 1.0]; 4], uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], colors: vec![], indices: vec![0, 1, 2, 0, 2, 3], groups: vec![], topology: None }
}

fn list(material: Material) -> DrawList {
	DrawList {
		meshes: vec![quad(1.0)],
		textures: vec![],
		materials: vec![material],
		items: vec![Item { mesh: MeshId(0), transform: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], materials: vec![MaterialId(0)], pick: PickId(1), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: false, render_order: 0, layer: Layer::Both }],
		lights: vec![],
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

/// generateMipmap's levels: down to 1 x 1, each the 2 x 2 box of the one above (sRGB bytes averaged as light).
#[test]
fn mip_chain_is_the_box_of_the_level_above() {
	let rgba: Vec<u8> = [[0u8, 0, 0, 0], [255, 255, 255, 255], [255, 0, 0, 255], [0, 255, 0, 255]].concat();
	let (levels, out) = cc_gpu::device::mip_chain(&rgba, 2, 2, false);
	assert_eq!(levels, 2);
	assert_eq!(&out[16..20], &[128, 128, 64, 191]);
	let (_, srgb) = cc_gpu::device::mip_chain(&rgba, 2, 2, true);
	// the mean of the light (0 + 1 + 1 + 0) / 4 = 0.5 in sRGB: 188
	assert_eq!(&srgb[16..20], &[188, 188, 137, 191]);
	let (levels, out) = cc_gpu::device::mip_chain(&vec![7u8; 256 * 256 * 4], 256, 256, false);
	assert_eq!(levels, 9);
	assert_eq!(out.len(), (0..9).map(|l| (256usize >> l).pow(2) * 4).sum::<usize>());
	assert!(out.iter().all(|&b| b == 7));
	println!("dev-surface mips: 256 x 256 in {levels} levels");
}

/// RoomEnvironment's PMREM: 256 faces, six levels (log2 256 - 3 + 1); the brightest texel of the mirror level is
/// an area light (emissive 17 to 100), the room's walls lit by its point light far below that.
#[test]
fn studio_room_is_prefiltered() {
	let t0 = std::time::Instant::now();
	let room = cc_gpu::pmrem::room_environment();
	let ms = t0.elapsed().as_secs_f64() * 1000.0;
	assert_eq!((room.size, room.levels), (256, 6));
	let (mut max, mut min) = (0f32, f32::INFINITY);
	for (l, _, _, _, t) in room.texels() {
		if l == 0 {
			max = max.max(t[0]);
			min = min.min(t[0]);
		}
	}
	println!("dev-surface studio room: made in {ms:.0} ms; level 0 from {min:.3} to {max:.1}");
	assert!(max > 15.0 && max <= 100.5, "an area light's emissive: {max}");
	assert!(min > 0.0 && min < 2.0, "a wall: {min}");
}

/// reflectWhenBare: on a stage with no environment, a material named in `Extras::reflect_when_bare` reflects the
/// studio room at its strength; the same material not named stays black (no light, no envMap).
#[test]
fn bare_stage_reflects_the_studio_room() {
	let mut r = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let metal = Material::Standard { base: base(), color: [0.8; 3], roughness: 0.32, metalness: 1.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, normal_map: None, roughness_map: None, env_map_intensity: 1.0 };
	let mut l = list(metal);
	let bare = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	l.ext.reflect_when_bare = vec![(MaterialId(0), 1.0)];
	let full = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	l.ext.reflect_when_bare = vec![(MaterialId(0), 0.35)];
	let part = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	println!("dev-surface reflect when bare: centre without {bare:?}, at 1 {full:?}, at 0.35 {part:?}");
	assert!(bare[0] < 3, "no light, no room: black ({bare:?})");
	assert!(full[0] > part[0] && part[0] > 3, "the room at its strength: {full:?} > {part:?}");
}

/// The pattern program's own `sheenRoughness` reaches the lit program (frame.rs's Physical has no field for it).
#[test]
fn a_program_sheen_roughness_is_read() {
	let mut r = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let lit = Material::Physical { base: base(), color: [0.2; 3], roughness: 0.95, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, clearcoat: 0.0, clearcoat_roughness: 0.0, transmission: 0.0, thickness: 0.0, ior: 1.5, sheen: 1.0, sheen_color: [1.0; 3] };
	let mut l = list(lit.clone());
	l.lights = vec![Light::Directional { color: [1.0; 3], intensity: 2.0, position: [0.0, 0.3, 1.0], target: [0.0; 3], shadow: None }];
	let tile = cc_gpu::material_look::pattern_texture("weave").expect("the weave tile");
	l.textures.push(tile);
	let lm = cc_gpu::material_look::look_mat(&cc_gpu::material_look::LookInput { material: Some("fabric".into()), ..Default::default() }, None);
	let pu = lm.pattern.expect("fabric has a pattern");
	let mut program = cc_gpu::stage_set::pattern_material(&lit, &pu, TextureId(0)).expect("the pattern program");
	l.materials[0] = program.clone();
	let default = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	if let Material::Program { uniforms, .. } = &mut program {
		uniforms.push(("sheenRoughness".into(), Param::Float(0.0001)));
	}
	l.materials[0] = program;
	let sharp = centre(&r.render(&l, T, Output::Color).expect("drawn"));
	println!("dev-surface sheen roughness: centre at three's default 1 {default:?}, at 0.0001 {sharp:?}");
	assert_ne!(default, sharp, "the uniform changes the sheen");
}

/// The studio room against three's own (`CC_ROOM_ORACLE`: a JSON file of level 0 of each face of three r187's
/// fromScene( RoomEnvironment, 0.04 ), read back in a headless browser as half floats). Same = every channel within two half-float steps (2^-9 relative) or 1e-3. Skipped without the file.
#[test]
fn studio_room_against_three() {
	let Ok(path) = std::env::var("CC_ROOM_ORACLE") else { return };
	let v = cc_doc::json::parse(&std::fs::read_to_string(path).expect("the oracle")).expect("json");
	let size = v.get("size").and_then(|x| x.as_f64()).unwrap_or(0.0) as u32;
	let room = cc_gpu::pmrem::room_environment();
	assert_eq!(size, room.size);
	let faces = v.get("faces").and_then(|f| f.as_arr()).expect("faces");
	let (mut same, mut all, mut worst, mut sum_js, mut sum_rs) = (0u64, 0u64, 0f64, 0f64, 0f64);
	for (face, data) in faces.iter().enumerate() {
		let data: Vec<f64> = data.as_arr().unwrap().iter().map(|x| cc_gpu::hdr::from_half(x.as_f64().unwrap())).collect();
		for y in 0..size {
			for x in 0..size {
				let mine = room.texel(0, face as u32, x, y);
				let i = ((y * size + x) * 4) as usize;
				for c in 0..3 {
					let (a, b) = (data[i + c], mine[c] as f64);
					let d = (a - b).abs();
					all += 1;
					sum_js += a;
					sum_rs += b;
					if d <= 1e-3 || d <= a.abs() * 2f64.powi(-9) {
						same += 1;
					}
					worst = worst.max(d / a.abs().max(1e-3));
				}
			}
		}
	}
	println!("dev-surface studio room vs three: level 0 channels {same} of {all} same; mean three {:.4}, port {:.4}; largest relative difference {worst:.3}", sum_js / all as f64, sum_rs / all as f64);
	// measured 1,179,618 of 1,179,648 (2026-12, box): at most one channel in 10,000 apart
	assert!(same * 10_000 >= all * 9_999, "the room against three: {same} of {all} channels the same");
}
