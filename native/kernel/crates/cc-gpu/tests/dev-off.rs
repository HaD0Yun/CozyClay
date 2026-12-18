//! Lane dev-off (PORT-BIND.md, the device's plain lit picture): a look material as the Studio draws it (a primitive's
//! preset, primitive-look.js; a sculpt part's copy, shared-sculpt.js; the record's tint, `tintSculpt`), the pattern
//! program without its tile, and MeshPhysicalMaterial's `specularIntensity` (the deck's 0, room.jsx).
//!
//! Lane tests (no corpus). The corpus measure is the picture measure of PORT-BIND.md (690 stills against the JS),
//! run by `tools/oracle/bind/video-frames.mjs` and `tools/oracle/picture/compare.mjs`.
use cc_doc::json::{parse, Value};
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::*;
use cc_gpu::material_look::{look_draw, look_mat, material_of, primitive_look, sculpt_tint, LookInput};
use cc_gpu::Gpu;

fn base() -> MaterialBase {
	MaterialBase { opacity: 1.0, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: false }
}

fn quad(half: f32) -> Mesh {
	let p = [[-half, -half, 0.0], [half, -half, 0.0], [half, half, 0.0], [-half, half, 0.0]];
	Mesh { positions: p.to_vec(), normals: vec![[0.0, 0.0, 1.0]; 4], uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], colors: vec![], indices: vec![0, 1, 2, 0, 2, 3], groups: vec![], topology: None }
}

/// One quad facing +z, seen from `eye` (looking at the origin), lit by a white directional light from `light`.
fn list(material: Material, eye: [f32; 3], light: [f32; 3]) -> DrawList {
	let world = look_at(eye);
	DrawList {
		meshes: vec![quad(1.0)],
		textures: vec![],
		materials: vec![material],
		items: vec![Item { mesh: MeshId(0), transform: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], materials: vec![MaterialId(0)], pick: PickId(1), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: false, render_order: 0, layer: Layer::Both }],
		lights: vec![Light::Directional { color: [1.0; 3], intensity: 2.0, position: light, target: [0.0; 3], shadow: None }],
		camera: Camera { world, projection: Projection::Perspective { fov_y_deg: 30.0, aspect: 1.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: true, shadows: ShadowKind::Off, background: Background::Color([0.0; 3]), environment: None, environment_intensity: 1.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	}
}

/// A camera at `eye` looking at the origin, +y up (column-major world matrix).
fn look_at(eye: [f32; 3]) -> Mat4 {
	let n = |v: [f32; 3]| {
		let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
		[v[0] / l, v[1] / l, v[2] / l]
	};
	let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
	let z = n(eye);
	let x = n(cross([0.0, 1.0, 0.0], z));
	let y = cross(z, x);
	[x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, eye[0], eye[1], eye[2], 1.0]
}

fn centre(p: &Pixels) -> [u8; 4] {
	let i = ((p.height / 2 * p.width + p.width / 2) * 4) as usize;
	[p.rgba[i], p.rgba[i + 1], p.rgba[i + 2], p.rgba[i + 3]]
}

const T: Target = Target { width: 64, height: 64 };

fn uniform<'a>(m: &'a Material, k: &str) -> Option<&'a Param> {
	match m {
		Material::Program { uniforms, .. } => uniforms.iter().find(|(n, _)| n == k).map(|(_, v)| v),
		_ => None,
	}
}

/// usePrimitiveLook: a preset when the record names a material or a finish (JS truthiness) and auto colour is off;
/// the primitive's extent (capsule, plane) and the side props.jsx passes.
#[test]
fn a_primitive_takes_its_preset() {
	let o = |s: &str| parse(s).unwrap();
	let look = primitive_look(&o(r##"{"renderer":"cube","material":"metal","finish":"satin","color":"#2a2c30"}"##), "cube", 0).expect("a preset");
	assert_eq!((look.material.as_deref(), look.finish.as_deref(), look.color.as_deref(), look.size, look.side), (Some("metal"), Some("satin"), Some("#2a2c30"), None, Some(0)));
	let plane = primitive_look(&o(r##"{"finish":"gloss"}"##), "plane", 2).expect("a finish alone");
	assert_eq!((plane.material, plane.size, plane.side), (None, Some([2.0, 2.0, 0.01]), Some(2)));
	assert!(primitive_look(&o(r##"{"color":"#ff0000"}"##), "cube", 0).is_none(), "no material, no finish: props.jsx's clay");
	assert!(primitive_look(&o(r##"{"material":"","finish":null}"##), "cube", 0).is_none(), "empty names are false");
	assert!(primitive_look(&o(r##"{"material":"metal","autoColor":"#88aacc"}"##), "cube", 0).is_none(), "auto colour paints flat");
	assert!(primitive_look(&o(r##"{"material":"metal","autoColor":null}"##), "cube", 0).is_some());
	println!("dev-off primitive look: 6 records read as usePrimitiveLook reads them");
}

/// The material a look draws: minted (a primitive's) with its pattern program, tile and the room's strength; a copy
/// (a sculpt part's) with neither, keeping its numbers; a copy whose sheen roughness frame.rs's Physical cannot hold
/// is the pattern program without a tile.
#[test]
fn minted_and_copied_looks() {
	let metal = look_mat(&LookInput { material: Some("metal".into()), ..Default::default() }, None);
	let minted = look_draw(&metal, material_of(&metal), true, Some(TextureId(3)));
	assert!(matches!(uniform(&minted.material, "lookMap"), Some(Param::Texture(TextureId(3)))), "the tile");
	assert_eq!(minted.reflect_when_bare, Some(1.0));
	let copy = look_draw(&metal, material_of(&metal), false, None);
	assert!(matches!(copy.material, Material::Standard { metalness, .. } if metalness == 1.0), "a copy keeps the numbers: {:?}", copy.material);
	assert_eq!(copy.reflect_when_bare, None);
	let fabric = look_mat(&LookInput { material: Some("fabric".into()), ..Default::default() }, None);
	let copy = look_draw(&fabric, material_of(&fabric), false, None);
	assert!(uniform(&copy.material, "lookMap").is_none(), "no tile on a copy");
	assert!(matches!(uniform(&copy.material, "sheenRoughness"), Some(Param::Float(x)) if (*x as f64 - fabric.sheen_roughness).abs() < 1e-6));
	let plastic = look_mat(&LookInput { material: Some("plastic".into()), ..Default::default() }, None);
	assert_eq!(look_draw(&plastic, material_of(&plastic), true, None).reflect_when_bare, Some(0.35));
	let clay = look_mat(&LookInput::default(), None);
	assert!(matches!(look_draw(&clay, material_of(&clay), true, None).material, Material::Standard { .. }));
	assert_eq!(look_draw(&clay, material_of(&clay), true, None).reflect_when_bare, None);
	println!("dev-off look draw: minted metal {:?}, copied fabric sheen roughness {}", minted.reflect_when_bare, fabric.sheen_roughness);
}

/// tintSculpt: the record's colour multiplies the parts' own; the default grey, no colour and auto colour leave them.
#[test]
fn sculpt_tint_is_the_records_colour() {
	let o = |s: &str| parse(s).unwrap();
	let t = sculpt_tint(&o(r##"{"color":"#e6e1d6"}"##)).expect("a tint");
	let want = cc_gpu::material_look::color_of("#e6e1d6").unwrap();
	assert_eq!(t, want);
	assert!(sculpt_tint(&o(r##"{"color":"#c2c6c8"}"##)).is_none(), "GREY_BOX");
	assert!(sculpt_tint(&o(r##"{"color":""}"##)).is_none());
	assert!(sculpt_tint(&Value::Obj(vec![])).is_none());
	assert!(sculpt_tint(&o(r##"{"color":"#e23b2e","autoColor":"#ffffff"}"##)).is_none());
	println!("dev-off sculpt tint: #e6e1d6 -> {t:?}");
}

/// The pattern program without a tile draws its lit material: the same pixels as the Physical it was made from
/// (sheen roughness 1, three's default, on both).
#[test]
fn a_tileless_look_program_draws_its_lit_material() {
	let mut r = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let lit = Material::Physical { base: base(), color: [0.3, 0.2, 0.1], roughness: 0.7, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, clearcoat: 0.0, clearcoat_roughness: 0.0, transmission: 0.0, thickness: 0.0, ior: 1.5, sheen: 1.0, sheen_color: [0.6; 3] };
	let mut program = cc_gpu::stage_set::look_program(&lit, None).expect("a program");
	if let Material::Program { uniforms, .. } = &mut program {
		uniforms.push(("sheenRoughness".into(), Param::Float(1.0)));
	}
	let eye = [0.0, 1.0, 3.0];
	let a = r.render(&list(lit, eye, [1.0, 2.0, 2.0]), T, Output::Color).expect("drawn");
	let b = r.render(&list(program, eye, [1.0, 2.0, 2.0]), T, Output::Color).expect("drawn");
	let worst = a.rgba.iter().zip(&b.rgba).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
	println!("dev-off tileless program: centre {:?} vs {:?}, largest channel difference {worst}", centre(&a), centre(&b));
	assert!(worst <= 1, "{worst}");
}

/// specularIntensity 0 (the deck): no highlight where the light mirrors into the eye; the same material with three's
/// default 1 shows one.
#[test]
fn the_decks_specular_intensity_is_read() {
	let mut r = GpuRenderer::new(Gpu::headless().expect("a GPU device"));
	let deck = cc_gpu::stage_set::deck_material(false);
	let mut shiny = deck.clone();
	if let Material::Program { uniforms, .. } = &mut shiny {
		for (k, v) in uniforms.iter_mut() {
			if k == "specularIntensity" {
				*v = Param::Float(1.0);
			}
			if k == "gridInk" {
				*v = Param::Vec2([0.0, 0.0]);
			}
		}
	}
	let mut matte = shiny.clone();
	if let Material::Program { uniforms, .. } = &mut matte {
		for (k, v) in uniforms.iter_mut() {
			if k == "specularIntensity" {
				*v = Param::Float(0.0);
			}
		}
	}
	// a grazing eye and the light at the mirror angle
	let eye = [0.0, 0.6, 3.0];
	let light = [0.0, -0.6, 3.0];
	let a = centre(&r.render(&list(matte, eye, light), T, Output::Color).expect("drawn"));
	let b = centre(&r.render(&list(shiny, eye, light), T, Output::Color).expect("drawn"));
	println!("dev-off deck specular intensity: centre at 0 {a:?}, at 1 {b:?}");
	assert!(b[0] > a[0] + 2, "the default intensity has a highlight the deck's 0 has not: {a:?} {b:?}");
}

/// pose-fade.js applyPoseFade with the record's own opacity: below 1 the object's mesh materials turn transparent at
/// their opacity times it, writing no depth; 1, absent or not a number: drawn as authored.
#[test]
fn an_objects_own_opacity_fades_its_materials() {
	let o = |s: &str| parse(s).unwrap();
	assert_eq!(cc_gpu::material_look::object_opacity(&o(r#"{"opacity":0.3}"#)), Some(0.3));
	assert_eq!(cc_gpu::material_look::object_opacity(&o(r#"{"opacity":1}"#)), None);
	assert_eq!(cc_gpu::material_look::object_opacity(&o(r#"{}"#)), None);
	assert_eq!(cc_gpu::material_look::object_opacity(&o(r#"{"opacity":"0.3"}"#)), None);
	let clay = look_mat(&LookInput::default(), None);
	let mut m = material_of(&clay);
	cc_gpu::material_look::fade_material(&mut m, 0.25);
	let Material::Standard { base, .. } = &m else { panic!("{m:?}") };
	assert!(base.transparent && !base.depth_write && (base.opacity - 0.25).abs() < 1e-6, "{base:?}");
	println!("dev-off object opacity: 0.25 -> transparent {}, opacity {}, depth write {}", base.transparent, base.opacity, base.depth_write);
}
