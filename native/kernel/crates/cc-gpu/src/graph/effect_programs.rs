//! Program slots 3 and 4 (graph/programs.rs). Owner: lane bind-effects (PORT-BIND.md).
//!
//! Slot 4: the effect programs of `src/effects/effect-meshes.js` (PARTICLE_VERTEX / PARTICLE_FRAGMENT, RIBBON_VERTEX
//! / RIBBON_FRAGMENT, SHADE, FRAGMENT_HEAD) as one WGSL body, [`EFFECT_WGSL`]. The same body is drawn two ways:
//! - in the colour picture by the graph's `effects` pass (graph/effects.rs) with its own pipeline, blended as the JS
//!   blends (One, OneMinusSrcAlpha on colour and alpha: premultiplied), after the scene pass;
//! - in the depth pass by the device (`device.rs`, `Mode::Depth`), when the material draws its own distance
//!   (`passDepth` 1, `allowOverride` false: render-passes.js `ownDepth`). The device blends SrcAlpha,
//!   OneMinusSrcAlpha, so there the fragment hands back the colour divided by its alpha (the grey of the ramp, at
//!   most 1: nothing is clamped) and the blend multiplies it back.
//!
//! The device draws one item once (no instances), so an effect mesh reaches a program as one item whose mesh is
//! `count` quads of zero-sized corners (indices `4i + [0, 2, 1, 2, 3, 1]`, PlaneGeometry(1, 1)'s order) and whose
//! per-instance attributes are a data texture (`instances`): each texel one f32's four bytes (little end first in
//! R), [`STRIDE`] floats an instance, [`PER_ROW`] instances a row, rows top first (`effect_meshes::data_texture`).
//! The vertex stage reads the instance and the corner from `vertex_index` (the index value: `4i + corner`). A pass
//! that swaps in its own material (normal, the ink prepass, a depth pass without `ownDepth`) draws the zero corners
//! as nothing, as the JS's zero instance matrices do. Two more points far out (not indexed) give the mesh three's
//! bounding sphere of an InstancedMesh with zero matrices: centred on the origin, never culled (frustumCulled false).
//!
//! Slot 3 (object glow halos) claims nothing: a halo is a three.js Sprite with a map, which the device's sprite
//! program draws (a dump's halo carries its map; the video's list needs `glow::halo_texture` on it, port/bind-effects.md).
//!
//! Material params of slot 4: p0 globalOpacity, passDepth, passNear, passFar; p1 passCurve, kind (0 particles,
//! 1 ribbons), fogged, blend (0: the device's SrcAlpha blend, 1: premultiplied, the effects pass). Textures: t0 the
//! puff atlas (particles), t1 the instance data.
use crate::device::{DrawOf, Program};
use crate::frame::{DrawList, MaterialBase, Param, TextureId};

/// Floats an instance takes in the data texture (particles use 15, ribbons 18).
pub const STRIDE: u32 = 20;
/// Instances a row of the data texture.
pub const PER_ROW: u32 = 16;
/// The program names an effect mesh's material carries (`effect_meshes`).
pub const PARTICLES: &str = "effects/particles";
pub const RIBBONS: &str = "effects/ribbons";
/// The tail of the name the device gives an effect material it leaves to the effects pass (`GpuRenderer::skipped`);
/// the pass takes exactly these names off.
pub const EFFECTS_PASS: &str = "(the effects pass)";

/// The body after the device's prelude (and, in the device, the lit programs' functions; in the effects pass
/// `device::LIGHTS_PRELUDE` only). `depth_ramp` is render-passes.js DEPTH_RAMP (passes.rs) put before it.
pub const EFFECT_WGSL: &str = r#"
// ---- effects/effect-meshes.js (program slot 4)
const FX_STRIDE: u32 = 20u;
const FX_PER_ROW: u32 = 16u;
const FX_PI: f32 = 3.141592653589793;
const FX_RECIPROCAL_PI: f32 = 0.3183098861837907;
// EMISSIVE_COVER.toFixed(2)
const FX_EMISSIVE_COVER: f32 = 0.85;

// one f32 of instance `i` at float `k` of the data texture (rows top first: the device stores the bottom row first)
fn fx_float(i: u32, k: u32) -> f32 {
	let dims = textureDimensions(t1);
	let x = (i % FX_PER_ROW) * FX_STRIDE + k;
	let row = i / FX_PER_ROW;
	let c = textureLoad(t1, vec2<i32>(i32(x), i32(dims.y - 1u - row)), 0);
	let b = vec4<u32>(round(c * 255.0));
	return bitcast<f32>(b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u));
}
fn fx_vec2(i: u32, k: u32) -> vec2<f32> { return vec2(fx_float(i, k), fx_float(i, k + 1u)); }
fn fx_vec3(i: u32, k: u32) -> vec3<f32> { return vec3(fx_float(i, k), fx_float(i, k + 1u), fx_float(i, k + 2u)); }
fn fx_vec4(i: u32, k: u32) -> vec4<f32> { return vec4(fx_float(i, k), fx_float(i, k + 1u), fx_float(i, k + 2u), fx_float(i, k + 3u)); }
// GLSL mod(): x - y * floor(x / y)
fn fx_mod(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }

struct FxOut {
	@builtin(position) clip: vec4<f32>,
	@location(0) uv: vec2<f32>,
	// particles: iColor; ribbons: rColor.rgb and the alpha along (vAlpha)
	@location(1) color: vec4<f32>,
	// x lit (vLit), y additive (vAdd), z across (vAcross)
	@location(2) misc: vec4<f32>,
	@location(3) view_pos: vec3<f32>,
}

@vertex fn vs_main(@builtin(vertex_index) vi: u32) -> FxOut {
	let i = vi / 4u;
	let corner = vi % 4u;
	// PlaneGeometry(1, 1): corners (-0.5, 0.5), (0.5, 0.5), (-0.5, -0.5), (0.5, -0.5); uv (x + 0.5, y + 0.5)
	let position = vec2(select(-0.5, 0.5, (corner & 1u) == 1u), select(0.5, -0.5, corner >= 2u));
	let uv = position + vec2(0.5);
	var o: FxOut;
	var mv: vec4<f32>;
	if (material.p[1].y < 0.5) {
		// PARTICLE_VERTEX: iPos 0..2, iParams 3..6, iColor 7..10, iStreak 11..14
		let iPos = fx_vec3(i, 0u);
		let iParams = fx_vec4(i, 3u);
		let iColor = fx_vec4(i, 7u);
		let iStreak = fx_vec4(i, 11u);
		let center = frame.view * vec4(iPos, 1.0);
		let streak = (frame.view * vec4(iStreak.xyz, 0.0)).xyz;
		let size = iParams.x;
		let len = length(streak.xy);
		var offset: vec2<f32>;
		if (len > size * 0.25) {
			let along = streak.xy / len;
			offset = along * position.y * (size + len) + vec2(-along.y, along.x) * position.x * size;
		} else {
			let c = cos(iParams.y);
			let s = sin(iParams.y);
			offset = size * vec2(c * position.x - s * position.y, s * position.x + c * position.y);
		}
		mv = center + vec4(offset, 0.0, 0.0);
		o.uv = (uv + vec2(fx_mod(iParams.z, 2.0), floor(iParams.z / 2.0))) * 0.5;
		o.color = iColor;
		o.misc = vec4(iParams.w, iStreak.w, 0.0, 0.0);
	} else {
		// RIBBON_VERTEX: rA0 0..2, rB0 3..5, rA1 6..8, rB1 9..11, rAlpha 12..13, rColor 14..17
		let along = position.x + 0.5;
		let across = position.y + 0.5;
		let world = mix(mix(fx_vec3(i, 0u), fx_vec3(i, 3u), across), mix(fx_vec3(i, 6u), fx_vec3(i, 9u), across), along);
		mv = frame.view * vec4(world, 1.0);
		let rAlpha = fx_vec2(i, 12u);
		let rColor = fx_vec4(i, 14u);
		o.uv = uv;
		o.color = vec4(rColor.rgb, mix(rAlpha.x, rAlpha.y, along));
		o.misc = vec4(0.0, rColor.a, across, 0.0);
	}
	o.clip = gl_to_wgpu_z(frame.projection * mv);
	o.view_pos = mv.xyz;
	return o;
}

// three's getDistanceAttenuation (stock: a ShaderMaterial has no look patch)
fn fx_distance_attenuation(d: f32, cutoff: f32, decay: f32) -> f32 {
	var f = 1.0 / max(pow(d, decay), 0.01);
	if (cutoff > 0.0) {
		let r = d / cutoff;
		let r2 = r * r;
		let x = clamp(1.0 - r2 * r2, 0.0, 1.0);
		f *= x * x;
	}
	return f;
}

// SHADE effectLight: the lights of LIGHTS_PRELUDE in three's order (hemisphere, directional, point, spot)
fn fx_light(base: vec3<f32>, view_pos: vec3<f32>) -> vec3<f32> {
	let n = vec3(0.0, 0.0, 1.0);
	var irradiance = light_info.ambient.rgb;
	let total = light_info.counts.y + light_info.counts.z + light_info.counts.w + light_info.counts2.x;
	for (var k = 0u; k < total; k++) {
		let l = lights[k];
		let kind = u32(l.kind.x + 0.5);
		if (kind == 1u) {
			// getHemisphereLightIrradiance: sky colour in color, its direction in position, ground colour in direction
			let w = 0.5 * dot(n, l.position.xyz) + 0.5;
			irradiance += mix(l.direction.xyz, l.color.rgb, w);
		} else if (kind == 2u) {
			irradiance += l.color.rgb * (0.55 + 0.45 * dot(n, l.direction.xyz));
		} else if (kind == 3u) {
			let to_light = l.position.xyz - view_pos;
			let d = length(to_light);
			irradiance += l.color.rgb * fx_distance_attenuation(d, l.params.x, l.params.y) * (0.55 + 0.45 * dot(n, to_light / max(d, 1e-4)));
		} else if (kind == 4u) {
			let to_light = l.position.xyz - view_pos;
			let d = length(to_light);
			let lv = to_light / max(d, 1e-4);
			let cone = smoothstep(l.params.z, l.params.w, dot(lv, l.direction.xyz));
			irradiance += l.color.rgb * cone * fx_distance_attenuation(d, l.params.x, l.params.y) * (0.55 + 0.45 * dot(n, lv));
		}
	}
	return base * irradiance * FX_RECIPROCAL_PI;
}

// SHADE effectOut: tone map and encode like every stage material, then fog (additive light fades into it), then
// premultiply
fn fx_out(color: vec3<f32>, alpha: f32, additive: f32, fog_depth: f32) -> vec4<f32> {
	var c = color;
	if (frame.output.tone_mapping != 0u) { c = tone_mapping(c); }
	c = linear_to_output_texel(vec4(c, 1.0)).rgb;
	if (material.p[1].z > 0.5 && frame.output.fog_kind != 0u) {
		var f = 0.0;
		if (frame.output.fog_kind == 2u) {
			let d = frame.output.fog_density;
			f = 1.0 - exp(-d * d * fog_depth * fog_depth);
		} else {
			f = smoothstep(frame.output.fog_near, frame.output.fog_far, fog_depth);
		}
		if (additive > 0.5) { c = c * (1.0 - f); } else { c = mix(c, frame.output.fog_color.rgb, f); }
	}
	return vec4(c * alpha, select(alpha, alpha * FX_EMISSIVE_COVER, additive > 0.5));
}

@fragment fn fs_main(v: FxOut) -> @location(0) vec4<f32> {
	let p = material.p[0];
	let particles = material.p[1].y < 0.5;
	let texel = textureSample(t0, s0, v.uv).r;
	var alpha: f32;
	if (particles) {
		alpha = v.color.a * texel * p.x;
	} else {
		alpha = v.color.a * pow(sin(FX_PI * v.misc.z), 0.6) * p.x;
	}
	if (alpha < 0.002) { discard; }
	var o: vec4<f32>;
	if (p.y > 0.5) {
		// effectDepth: the depth pass's value at this view position (the pass's own ramp), premultiplied
		o = vec4(vec3(depth_ramp(-v.view_pos.z, p.z, p.w, material.p[1].x)) * alpha, alpha);
	} else {
		// particles: lit when vLit; ribbons: lit unless additive
		var lit = v.misc.x > 0.5;
		if (!particles) { lit = v.misc.y < 0.5; }
		var base = v.color.rgb;
		if (lit) { base = fx_light(v.color.rgb, v.view_pos); }
		o = fx_out(base, alpha, v.misc.y, -v.view_pos.z);
	}
	if (material.p[1].w < 0.5 && o.a > 0.0) { o = vec4(o.rgb / o.a, o.a); }
	return o;
}
"#;

/// render-passes.js DEPTH_RAMP then [`EFFECT_WGSL`].
fn body() -> &'static str {
	static BODY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
	BODY.get_or_init(|| format!("{}{}", crate::passes::DEPTH_RAMP_WGSL, EFFECT_WGSL))
}

/// The WGSL body of slot 3 or 4.
pub fn wgsl(i: u16) -> Option<&'static str> {
	match i {
		4 => Some(body()),
		_ => None,
	}
}

/// Slot 3 or 4 reads the lights.
pub fn is_lit(i: u16) -> bool {
	i == 4
}

/// The effect pass is turned off by a measure (`CC_GPU_PASSES_OFF=effects`, natively only): then the device does not
/// draw an effect's own depth either, so the pass on and off show all an effect changes.
pub fn effects_off() -> bool {
	#[cfg(not(target_arch = "wasm32"))]
	{
		std::env::var("CC_GPU_PASSES_OFF").is_ok_and(|v| v.split(',').any(|x| x.trim() == "effects"))
	}
	#[cfg(target_arch = "wasm32")]
	{
		false
	}
}

fn uniform<'a>(uniforms: &'a [(String, Param)], k: &str) -> Option<&'a Param> {
	uniforms.iter().find(|(n, _)| n == k).map(|(_, v)| v)
}

/// A float uniform of an effect material.
pub fn ufloat(uniforms: &[(String, Param)], k: &str, d: f32) -> f32 {
	match uniform(uniforms, k) {
		Some(Param::Float(x)) => *x,
		Some(Param::Int(x)) => *x as f32,
		Some(Param::Bool(b)) => *b as u8 as f32,
		_ => d,
	}
}

/// A texture uniform of an effect material.
pub fn utexture(uniforms: &[(String, Param)], k: &str) -> Option<TextureId> {
	match uniform(uniforms, k) {
		Some(Param::Texture(t)) => Some(*t),
		_ => None,
	}
}

/// The params of slot 4 for an effect material (`blend` 1 in the effects pass, 0 in the device).
pub fn params(name: &str, base: &MaterialBase, uniforms: &[(String, Param)], blend: f32) -> [[f32; 4]; 16] {
	let mut p = [[0f32; 4]; 16];
	p[0] = [ufloat(uniforms, "globalOpacity", 1.0), ufloat(uniforms, "passDepth", 0.0), ufloat(uniforms, "passNear", 0.1), ufloat(uniforms, "passFar", 40.0)];
	p[1] = [ufloat(uniforms, "passCurve", 0.0), (name == RIBBONS) as u8 as f32, base.fog as u8 as f32, blend];
	p
}

/// The draw of `name` when slot 3 or 4 claims it (see `programs::draw_of`): an effect material that draws its own
/// distance (the depth pass) is drawn by the device; in the colour picture the effects pass draws it, so the device
/// draws around it and names it (graph/effects.rs takes the name off once it drew it).
pub fn draw_of(name: &str, base: &MaterialBase, uniforms: &[(String, Param)], list: &DrawList) -> Option<Result<DrawOf, String>> {
	if name != PARTICLES && name != RIBBONS {
		return None;
	}
	let _ = list;
	if effects_off() {
		return Some(Err(format!("{name} (effects off)")));
	}
	let Some(data) = utexture(uniforms, "instances") else { return Some(Err(format!("{name} without its instance data"))) };
	if ufloat(uniforms, "passDepth", 0.0) <= 0.5 {
		return Some(Err(format!("{name} {EFFECTS_PASS}")));
	}
	let p = params(name, base, uniforms, 0.0);
	Some(Ok(DrawOf::new(Program::Slot(4), base.clone(), p, [utexture(uniforms, "map"), Some(data), None, None, None, None])))
}
