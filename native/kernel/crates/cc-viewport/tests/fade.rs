//! capture-fade.js `withFaded`'s copy of a material (`m.clone()`, transparent, FADE_OPACITY of its opacity, no depth
//! write), as three's `Material.clone()` leaves it: a lit material loses the finish's surface look and its pattern.
use cc_gpu::frame::{Blend, Material, MaterialBase, Param, Side};
use cc_viewport::capture::{faded_copy, FADE_OPACITY};

fn base(opacity: f32) -> MaterialBase {
	MaterialBase { opacity, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: true }
}

fn base_of(m: &Material) -> &MaterialBase {
	match m {
		Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => base,
	}
}

#[test]
fn an_unlit_copy_is_see_through_and_keeps_its_kind() {
	let (see, lit) = faded_copy(&Material::Basic { base: base(0.5), color: [1.0, 0.5, 0.25], map: None });
	assert!(!lit);
	let b = base_of(&see);
	assert!(b.transparent && !b.depth_write);
	assert_eq!(b.opacity, 0.5 * FADE_OPACITY);
}

#[test]
fn a_pattern_copy_loses_its_pattern() {
	let m = Material::Program {
		base: base(1.0),
		program: cc_gpu::stage_set::PATTERN_PROGRAM.into(),
		uniforms: vec![("color".into(), Param::Vec3([1.0, 1.0, 1.0])), ("lookTile".into(), Param::Float(2.0)), ("lookAmount".into(), Param::Float(0.4))],
	};
	let (see, lit) = faded_copy(&m);
	assert!(lit);
	let Material::Program { uniforms, base, .. } = &see else { panic!("a program stays a program") };
	assert_eq!(uniforms.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["color"]);
	assert_eq!(base.opacity, FADE_OPACITY);
}
