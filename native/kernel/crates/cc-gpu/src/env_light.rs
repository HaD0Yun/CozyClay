//! Image-based light: the environment map on lit surfaces.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/envmap_physical_pars_fragment.glsl.js 117`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/envmap_common_pars_fragment.glsl.js (roughnessToMip)`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/lights_fragment_maps.glsl.js` (with stage-finish-surface.js IBL_BANDS)
//! - `src/stage-sky.jsx (scene.environment, environmentIntensity) as data`
//!
//! Measured by: pictures.
//!
//! three r187's PMREM is a cube map with one mip level per roughness (pmrem.rs); the light group binds it as a 2D
//! atlas (`env_map`, pmrem.rs [`crate::pmrem::CubeUv`] layout) because the device's group 3 has a 2D binding there.
//! `light_info.environment`: x the scene's environmentIntensity (three's envMapIntensity of a material without its
//! own map), y 1 when the scene has an environment, z the face size of level 0 (0: none uploaded, no image light).
//! The environment rotation (scene.environmentRotation) has no slot yet: identity (port/picture-surface.md).

/// WGSL of `getIBLIrradiance` / `getIBLRadiance` over the PMREM atlas, and the bands' environment light.
pub const WGSL: &str = r#"
fn env_present() -> bool { return light_info.environment.y > 0.5 && light_info.environment.z > 0.5; }
fn env_size() -> f32 { return light_info.environment.z; }
// ENVMAP_MAX_LOD: log2(size) - LOD_MIN (3)
fn env_max_lod() -> f32 { return log2(env_size()) - 3.0; }
// the atlas (pmrem.rs CubeUv): level l below the levels before it (each 2 faces tall), faces in a 3 x 2 grid
fn env_face_uv(d: vec3<f32>) -> vec3<f32> {
	let a = abs(d);
	var face: f32;
	var sc: f32;
	var tc: f32;
	var ma: f32;
	if (a.x >= a.y && a.x >= a.z) {
		ma = a.x;
		if (d.x > 0.0) { face = 0.0; sc = -d.z; tc = -d.y; } else { face = 1.0; sc = d.z; tc = -d.y; }
	} else if (a.y >= a.z) {
		ma = a.y;
		if (d.y > 0.0) { face = 2.0; sc = d.x; tc = d.z; } else { face = 3.0; sc = d.x; tc = -d.z; }
	} else {
		ma = a.z;
		if (d.z > 0.0) { face = 4.0; sc = d.x; tc = -d.y; } else { face = 5.0; sc = -d.x; tc = -d.y; }
	}
	return vec3((sc / ma + 1.0) * 0.5, (tc / ma + 1.0) * 0.5, face);
}
fn env_level(d: vec3<f32>, level: f32) -> vec3<f32> {
	let size = env_size();
	let s = size / exp2(level);
	// rows of the levels before this one: the sum of 2 * (size >> k) for k < level = 4 * size * (1 - 2^-level)
	let y0 = 2.0 * size * 2.0 * (1.0 - exp2(-level));
	let f = env_face_uv(d);
	let col = f.z % 3.0;
	let row = floor(f.z / 3.0);
	// bilinear within the face (clamped half a texel inside it)
	let p = clamp(f.xy * s, vec2(0.5), vec2(s - 0.5));
	let dims = vec2<f32>(textureDimensions(env_map, 0));
	let uv = (vec2(col * s, y0 + row * s) + p) / dims;
	return textureSampleLevel(env_map, env_sampler, uv, 0.0).rgb;
}
// textureLod( envMap, dir, lod ) with LinearMipmapLinear filtering
fn env_sample(d: vec3<f32>, lod: f32) -> vec3<f32> {
	let l = clamp(lod, 0.0, env_max_lod());
	let l0 = floor(l);
	let l1 = min(l0 + 1.0, env_max_lod());
	return mix(env_level(d, l0), env_level(d, l1), l - l0);
}
fn roughnessToMip(roughness: f32) -> f32 {
	let r = clamp(roughness, 0.0, 1.0);
	return env_max_lod() * r * (2.0 - r);
}
fn getIBLIrradiance(normal: vec3<f32>) -> vec3<f32> {
	let world_normal = by_inverse_view(normal);
	return PI * env_sample(world_normal, env_max_lod()) * light_info.environment.x;
}
fn getIBLRadiance(view_dir: vec3<f32>, normal: vec3<f32>, roughness: f32) -> vec3<f32> {
	var reflect_vec = reflect(-view_dir, normal);
	reflect_vec = normalize(mix(reflect_vec, normal, pow4(roughness)));
	reflect_vec = by_inverse_view(reflect_vec);
	return env_sample(reflect_vec, roughnessToMip(roughness)) * light_info.environment.x;
}
// IBL_BANDS: the hemisphere's three flat values read from the map (up, sideways toward the face's heading, down)
fn cozy_ibl_irradiance(s: CozySurface, geometry_normal: vec3<f32>) -> vec3<f32> {
	if (!s.bands) { return getIBLIrradiance(geometry_normal); }
	let up = normalize((frame.view * vec4(0.0, 1.0, 0.0, 0.0)).xyz);
	let y = dot(geometry_normal, up);
	var side = geometry_normal - up * y;
	side /= max(length(side), 0.001);
	return mix(mix(getIBLIrradiance(-up), getIBLIrradiance(side), smoothstep(-0.52, -0.48, y)), getIBLIrradiance(up), smoothstep(0.48, 0.52, y));
}
"#;

/// The module against the JS original's records (tests/traces.rs runs it). The environment light is measured on the
/// pictures; here: the documents whose dumps light with an environment, and whether the draw list can hand it over
/// (frame.rs has no cube texture, so every such capture is listed as not drawn with its environment).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	let mut out = vec![];
	for (doc, name) in inputs.captures() {
		if !name.ends_with("-f0") || name.starts_with("pass-") {
			continue;
		}
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Some(dump) = cap.dump.as_ref() else { continue };
		if dump.scene.get("environment").is_none_or(|e| e.is_null()) {
			continue;
		}
		out.push(crate::measure::CaseResult::differs(format!("{doc}/{name}"), "scene.environment: the dump holds no texels and frame.rs no cube texture; drawn without image light"));
	}
	out
}
