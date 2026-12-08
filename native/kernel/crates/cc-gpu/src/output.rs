//! Tone mapping, exposure, the output encoding and the fog, as three's chunks.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/tonemapping_pars_fragment.glsl.js 200`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/colorspace_pars_fragment.glsl.js 15`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/fog_fragment.glsl.js, fog_pars_fragment.glsl.js`
//! - `node_modules/three/src/renderers/webgl/WebGLPrograms.js` (tone mapping and the output colour space only on the
//!   canvas and on a target flagged `isXRRenderTarget`; a plain target gets neither)
//! - `src/stage-capture.jsx` (the canvas-like target: tone mapped and encoded in the material)
//!
//! Measured by: pictures, and `check`: the WGSL against the CPU reference on a sweep (the GPU's own float rounding).
use crate::frame::ToneMapping;

/// three's constants (`NoToneMapping` 0 .. `NeutralToneMapping` 7).
pub fn tone_mapping_of(three: f64) -> ToneMapping {
	match three as i64 {
		1 => ToneMapping::Linear,
		2 => ToneMapping::Reinhard,
		3 => ToneMapping::Cineon,
		4 => ToneMapping::AcesFilmic,
		6 => ToneMapping::AgX,
		7 => ToneMapping::Neutral,
		// 5 is CustomToneMapping (`return color`): no curve; 0 is none
		_ => ToneMapping::None,
	}
}

/// The number the WGSL switches on (`OutputParams::tone_mapping`).
pub fn tone_mapping_number(t: ToneMapping) -> u32 {
	match t {
		ToneMapping::None => 0,
		ToneMapping::Linear => 1,
		ToneMapping::Reinhard => 2,
		ToneMapping::Cineon => 3,
		ToneMapping::AcesFilmic => 4,
		ToneMapping::AgX => 6,
		ToneMapping::Neutral => 7,
	}
}

fn sat(x: f32) -> f32 {
	x.clamp(0.0, 1.0)
}

fn mul3(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
	// GLSL mat3(c0, c1, c2) * v: columns
	[m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2], m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2], m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2]]
}

const ACES_IN: [[f32; 3]; 3] = [[0.59719, 0.07600, 0.02840], [0.35458, 0.90834, 0.13383], [0.04823, 0.01566, 0.83777]];
const ACES_OUT: [[f32; 3]; 3] = [[1.60475, -0.10208, -0.00327], [-0.53108, 1.10813, -0.07276], [-0.07367, -0.00605, 1.07602]];
const REC2020_TO_SRGB: [[f32; 3]; 3] = [[1.6605, -0.1246, -0.0182], [-0.5876, 1.1329, -0.1006], [-0.0728, -0.0083, 1.1187]];
const SRGB_TO_REC2020: [[f32; 3]; 3] = [[0.6274, 0.0691, 0.0164], [0.3293, 0.9195, 0.0880], [0.0433, 0.0113, 0.8956]];
const AGX_INSET: [[f32; 3]; 3] = [[0.856627153315983, 0.137318972929847, 0.11189821299995], [0.0951212405381588, 0.761241990602591, 0.0767994186031903], [0.0482516061458583, 0.101439036467562, 0.811302368396859]];
const AGX_OUTSET: [[f32; 3]; 3] = [[1.1271005818144368, -0.1413297634984383, -0.14132976349843826], [-0.11060664309660323, 1.157823702216272, -0.11060664309660294], [-0.016493938717834573, -0.016493938717834257, 1.2519364065950405]];

/// three's tone curves on one linear colour at `exposure` (the CPU reference of the WGSL below).
pub fn tone_map(kind: ToneMapping, exposure: f32, rgb: [f32; 3]) -> [f32; 3] {
	let m = |c: [f32; 3], f: &dyn Fn(f32) -> f32| [f(c[0]), f(c[1]), f(c[2])];
	match kind {
		ToneMapping::None => rgb,
		ToneMapping::Linear => m(rgb, &|c| sat(exposure * c)),
		ToneMapping::Reinhard => m(rgb, &|c| {
			let c = c * exposure;
			sat(c / (1.0 + c))
		}),
		ToneMapping::Cineon => m(rgb, &|c| {
			let c = (c * exposure - 0.004).max(0.0);
			((c * (6.2 * c + 0.5)) / (c * (6.2 * c + 1.7) + 0.06)).powf(2.2)
		}),
		ToneMapping::AcesFilmic => {
			let c = m(rgb, &|c| c * (exposure / 0.6));
			let c = mul3(ACES_IN, c);
			let c = m(c, &|v| {
				let a = v * (v + 0.0245786) - 0.000090537;
				let b = v * (0.983729 * v + 0.4329510) + 0.238081;
				a / b
			});
			m(mul3(ACES_OUT, c), &sat)
		}
		ToneMapping::AgX => {
			let c = m(rgb, &|c| c * exposure);
			let c = mul3(AGX_INSET, mul3(SRGB_TO_REC2020, c));
			let (lo, hi) = (-12.47393f32, 4.026069f32);
			let c = m(c, &|v| {
				let x = ((v.max(1e-10).log2() - lo) / (hi - lo)).clamp(0.0, 1.0);
				let (x2, x4) = (x * x, x * x * x * x);
				15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232
			});
			let c = m(mul3(AGX_OUTSET, c), &|v| v.max(0.0).powf(2.2));
			m(mul3(REC2020_TO_SRGB, c), &|v| v.clamp(0.0, 1.0))
		}
		ToneMapping::Neutral => {
			let (start, desat) = (0.8f32 - 0.04, 0.15f32);
			let mut c = m(rgb, &|c| c * exposure);
			let x = c[0].min(c[1].min(c[2]));
			let offset = if x < 0.08 { x - 6.25 * x * x } else { 0.04 };
			c = m(c, &|v| v - offset);
			let peak = c[0].max(c[1].max(c[2]));
			if peak < start {
				return c;
			}
			let d = 1.0 - start;
			let new_peak = 1.0 - d * d / (peak + d - start);
			c = m(c, &|v| v * (new_peak / peak));
			let g = 1.0 - 1.0 / (desat * (peak - new_peak) + 1.0);
			m(c, &|v| v + (new_peak - v) * g)
		}
	}
}

/// Linear to sRGB as three encodes on output (`sRGBTransferOETF`).
pub fn srgb_encode(c: f32) -> f32 {
	if c <= 0.0031308 {
		c * 12.92
	} else {
		c.powf(0.41666) * 1.055 - 0.055
	}
}

/// sRGB to linear (`sRGBTransferEOTF`).
pub fn srgb_decode(c: f32) -> f32 {
	if c <= 0.04045 {
		c * 0.0773993808
	} else {
		(c * 0.9478672986 + 0.0521327014).powf(2.4)
	}
}

/// The fog's share at view depth `depth` (`fog_fragment`): linear by smoothstep, exp2 by density.
pub fn fog_factor(fog: &crate::frame::Fog, depth: f32) -> f32 {
	match *fog {
		crate::frame::Fog::Linear { near, far, .. } => {
			let t = ((depth - near) / (far - near)).clamp(0.0, 1.0);
			t * t * (3.0 - 2.0 * t)
		}
		crate::frame::Fog::Exp2 { density, .. } => 1.0 - (-density * density * depth * depth).exp(),
	}
}

/// The WGSL of the tone curves, the encoding and the fog, as three's chunks (included by every lit and unlit shader,
/// after `device::PRELUDE`, which declares `frame.output` (`OutputParams`)). A material's fragment ends with
/// `finish_output(colour, view_depth, tone_mapped, fogged)`: tonemapping_fragment, colorspace_fragment, fog_fragment,
/// premultiplied_alpha_fragment in three's order.
pub const WGSL: &str = r#"
// ---- tonemapping_pars_fragment
fn tm_linear(color: vec3<f32>, e: f32) -> vec3<f32> { return clamp(e * color, vec3(0.0), vec3(1.0)); }
fn tm_reinhard(color0: vec3<f32>, e: f32) -> vec3<f32> { let color = color0 * e; return clamp(color / (vec3(1.0) + color), vec3(0.0), vec3(1.0)); }
fn tm_cineon(color0: vec3<f32>, e: f32) -> vec3<f32> {
	let color = max(vec3(0.0), color0 * e - 0.004);
	return pow((color * (6.2 * color + 0.5)) / (color * (6.2 * color + 1.7) + 0.06), vec3(2.2));
}
fn rrt_and_odt_fit(v: vec3<f32>) -> vec3<f32> {
	let a = v * (v + 0.0245786) - 0.000090537;
	let b = v * (0.983729 * v + 0.4329510) + 0.238081;
	return a / b;
}
fn tm_aces(color0: vec3<f32>, e: f32) -> vec3<f32> {
	let aces_in = mat3x3<f32>(vec3(0.59719, 0.07600, 0.02840), vec3(0.35458, 0.90834, 0.13383), vec3(0.04823, 0.01566, 0.83777));
	let aces_out = mat3x3<f32>(vec3(1.60475, -0.10208, -0.00327), vec3(-0.53108, 1.10813, -0.07276), vec3(-0.07367, -0.00605, 1.07602));
	var color = color0 * (e / 0.6);
	color = aces_in * color;
	color = rrt_and_odt_fit(color);
	color = aces_out * color;
	return clamp(color, vec3(0.0), vec3(1.0));
}
fn agx_contrast(x: vec3<f32>) -> vec3<f32> {
	let x2 = x * x;
	let x4 = x2 * x2;
	return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}
fn tm_agx(color0: vec3<f32>, e: f32) -> vec3<f32> {
	let rec2020_to_srgb = mat3x3<f32>(vec3(1.6605, -0.1246, -0.0182), vec3(-0.5876, 1.1329, -0.1006), vec3(-0.0728, -0.0083, 1.1187));
	let srgb_to_rec2020 = mat3x3<f32>(vec3(0.6274, 0.0691, 0.0164), vec3(0.3293, 0.9195, 0.0880), vec3(0.0433, 0.0113, 0.8956));
	let inset = mat3x3<f32>(vec3(0.856627153315983, 0.137318972929847, 0.11189821299995), vec3(0.0951212405381588, 0.761241990602591, 0.0767994186031903), vec3(0.0482516061458583, 0.101439036467562, 0.811302368396859));
	let outset = mat3x3<f32>(vec3(1.1271005818144368, -0.1413297634984383, -0.14132976349843826), vec3(-0.11060664309660323, 1.157823702216272, -0.11060664309660294), vec3(-0.016493938717834573, -0.016493938717834257, 1.2519364065950405));
	let lo = -12.47393;
	let hi = 4.026069;
	var color = color0 * e;
	color = srgb_to_rec2020 * color;
	color = inset * color;
	color = max(color, vec3(1e-10));
	color = log2(color);
	color = (color - lo) / (hi - lo);
	color = clamp(color, vec3(0.0), vec3(1.0));
	color = agx_contrast(color);
	color = outset * color;
	color = pow(max(vec3(0.0), color), vec3(2.2));
	color = rec2020_to_srgb * color;
	return clamp(color, vec3(0.0), vec3(1.0));
}
fn tm_neutral(color0: vec3<f32>, e: f32) -> vec3<f32> {
	let start = 0.8 - 0.04;
	let desat = 0.15;
	var color = color0 * e;
	let x = min(color.r, min(color.g, color.b));
	var offset = 0.04;
	if (x < 0.08) { offset = x - 6.25 * x * x; }
	color = color - offset;
	let peak = max(color.r, max(color.g, color.b));
	if (peak < start) { return color; }
	let d = 1.0 - start;
	let new_peak = 1.0 - d * d / (peak + d - start);
	color = color * (new_peak / peak);
	let g = 1.0 - 1.0 / (desat * (peak - new_peak) + 1.0);
	return mix(color, vec3(new_peak), g);
}
fn tone_mapping(color: vec3<f32>) -> vec3<f32> {
	let e = frame.output.exposure;
	switch (frame.output.tone_mapping) {
		case 1u: { return tm_linear(color, e); }
		case 2u: { return tm_reinhard(color, e); }
		case 3u: { return tm_cineon(color, e); }
		case 4u: { return tm_aces(color, e); }
		case 6u: { return tm_agx(color, e); }
		case 7u: { return tm_neutral(color, e); }
		default: { return color; }
	}
}
// ---- colorspace_pars_fragment
fn srgb_transfer_oetf(v: vec4<f32>) -> vec4<f32> {
	return vec4(select(pow(v.rgb, vec3(0.41666)) * 1.055 - vec3(0.055), v.rgb * 12.92, v.rgb <= vec3(0.0031308)), v.a);
}
fn srgb_transfer_eotf(v: vec4<f32>) -> vec4<f32> {
	return vec4(select(pow(v.rgb * 0.9478672986 + vec3(0.0521327014), vec3(2.4)), v.rgb * 0.0773993808, v.rgb <= vec3(0.04045)), v.a);
}
fn linear_to_output_texel(v: vec4<f32>) -> vec4<f32> {
	if (frame.output.srgb_output != 0u) { return srgb_transfer_oetf(v); }
	return v;
}
// ---- fog_fragment
fn fog_mix(rgb: vec3<f32>, view_depth: f32) -> vec3<f32> {
	if (frame.output.fog_kind == 1u) {
		let f = smoothstep(frame.output.fog_near, frame.output.fog_far, view_depth);
		return mix(rgb, frame.output.fog_color.rgb, f);
	}
	if (frame.output.fog_kind == 2u) {
		let d = frame.output.fog_density;
		let f = 1.0 - exp(-d * d * view_depth * view_depth);
		return mix(rgb, frame.output.fog_color.rgb, f);
	}
	return rgb;
}
// three's fragment tail: tonemapping_fragment, colorspace_fragment, fog_fragment, premultiplied_alpha_fragment.
fn finish_output(c: vec4<f32>, view_depth: f32, tone_mapped: bool, fogged: bool, premultiplied: bool) -> vec4<f32> {
	var o = c;
	if (tone_mapped && frame.output.tone_mapping != 0u) { o = vec4(tone_mapping(o.rgb), o.a); }
	o = linear_to_output_texel(o);
	if (fogged) { o = vec4(fog_mix(o.rgb, view_depth), o.a); }
	if (premultiplied) { o = vec4(o.rgb * o.a, o.a); }
	return o;
}
"#;

/// The module check: the CPU reference against a sweep the JS values are known for (three's curves at exposure 1
/// on grey levels, computed from the GLSL formulas), so a later change to either is seen. Pictures measure the WGSL.
pub fn check(_inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	// (curve, input, expected) from the GLSL formulas above, by hand in f64
	let rows: [(ToneMapping, f32, f64); 6] = [
		(ToneMapping::Linear, 0.5, 0.5),
		(ToneMapping::Reinhard, 1.0, 0.5),
		(ToneMapping::None, 0.25, 0.25),
		(ToneMapping::Linear, 2.0, 1.0),
		(ToneMapping::Reinhard, 3.0, 0.75),
		(ToneMapping::Cineon, 0.0, 0.0),
	];
	let mut out: Vec<CaseResult> = rows
		.iter()
		.map(|(k, x, want)| {
			let got = tone_map(*k, 1.0, [*x; 3])[0] as f64;
			let name = format!("tone_map {k:?} {x}");
			if (got - want).abs() <= 1e-6 { CaseResult::same(name) } else { CaseResult::differs(name, format!("{got} vs {want}")) }
		})
		.collect();
	for (x, want) in [(0.0f32, 0.0f64), (1.0, 1.0), (0.002, 0.02584)] {
		let got = srgb_encode(x) as f64;
		let name = format!("srgb_encode {x}");
		out.push(if (got - want).abs() <= 1e-4 { CaseResult::same(name) } else { CaseResult::differs(name, format!("{got} vs {want}")) });
	}
	out
}
