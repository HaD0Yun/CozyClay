//! See-through materials (MeshPhysicalMaterial transmission: the page's glass).
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/transmission_pars_fragment.glsl.js 235`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/transmission_fragment.glsl.js 36`
//! - `node_modules/three/src/renderers/WebGLRenderer.js (renderTransmissionPass: the opaque draw into a mip-mapped target first)`
//! - `src/material-presets.js (GLASS_PANE_OPACITY)`
//!
//! Measured by: pictures of documents with glass.
//!
//! The transmission pass (the opaque and back faces drawn first into a mip-mapped half-float target) is the device's
//! (device.rs `draw_scene_mode`, lane bind-surface: renderTransmissionPass with its mip chain); the lit program reads
//! that target as `t4` / `s4` (the alpha map's slot, which no material of the page uses). The dumps keep no
//! transmission value, so the oracle's lists carry none and every capture with a see-through material in the stock
//! draw is listed by [`check`]; the pass is measured on a list of its own (tests/bind-surface.rs). Under the toon and plain looks glass is a plain
//! pane (surface_look.rs), which needs no transmission pass. No attenuation (attenuationDistance is infinite in every
//! material the page makes) and no dispersion.

/// WGSL of `getIBLVolumeRefraction` and the transmission mix (`transmission_mix` returns three's `transmitted`: rgb
/// and a).
pub const WGSL: &str = r#"
fn tr_w0(a: f32) -> f32 { return (1.0 / 6.0) * (a * (a * (-a + 3.0) - 3.0) + 1.0); }
fn tr_w1(a: f32) -> f32 { return (1.0 / 6.0) * (a * a * (3.0 * a - 6.0) + 4.0); }
fn tr_w2(a: f32) -> f32 { return (1.0 / 6.0) * (a * (a * (-3.0 * a + 3.0) + 3.0) + 1.0); }
fn tr_w3(a: f32) -> f32 { return (1.0 / 6.0) * (a * a * a); }
fn tr_g0(a: f32) -> f32 { return tr_w0(a) + tr_w1(a); }
fn tr_g1(a: f32) -> f32 { return tr_w2(a) + tr_w3(a); }
fn tr_h0(a: f32) -> f32 { return -1.0 + tr_w1(a) / (tr_w0(a) + tr_w1(a)); }
fn tr_h1(a: f32) -> f32 { return 1.0 + tr_w3(a) / (tr_w2(a) + tr_w3(a)); }
fn tr_bicubic(uv0: vec2<f32>, texel_size: vec4<f32>, lod: f32) -> vec4<f32> {
	let uv = uv0 * texel_size.zw + 0.5;
	let iuv = floor(uv);
	let fuv = fract(uv);
	let g0x = tr_g0(fuv.x);
	let g1x = tr_g1(fuv.x);
	let h0x = tr_h0(fuv.x);
	let h1x = tr_h1(fuv.x);
	let h0y = tr_h0(fuv.y);
	let h1y = tr_h1(fuv.y);
	let p0 = (vec2(iuv.x + h0x, iuv.y + h0y) - 0.5) * texel_size.xy;
	let p1 = (vec2(iuv.x + h1x, iuv.y + h0y) - 0.5) * texel_size.xy;
	let p2 = (vec2(iuv.x + h0x, iuv.y + h1y) - 0.5) * texel_size.xy;
	let p3 = (vec2(iuv.x + h1x, iuv.y + h1y) - 0.5) * texel_size.xy;
	return tr_g0(fuv.y) * (g0x * textureSampleLevel(t4, s4, p0, lod) + g1x * textureSampleLevel(t4, s4, p1, lod)) +
		tr_g1(fuv.y) * (g0x * textureSampleLevel(t4, s4, p2, lod) + g1x * textureSampleLevel(t4, s4, p3, lod));
}
fn tr_texture_bicubic(uv: vec2<f32>, lod: f32) -> vec4<f32> {
	let levels = i32(textureNumLevels(t4));
	let f_lod_size = vec2<f32>(textureDimensions(t4, min(i32(lod), levels - 1)));
	let c_lod_size = vec2<f32>(textureDimensions(t4, min(i32(lod + 1.0), levels - 1)));
	let f_sample = tr_bicubic(uv, vec4(1.0 / f_lod_size, f_lod_size), floor(lod));
	let c_sample = tr_bicubic(uv, vec4(1.0 / c_lod_size, c_lod_size), ceil(lod));
	return mix(f_sample, c_sample, fract(lod));
}
fn tr_volume_ray(n: vec3<f32>, v: vec3<f32>, thickness: f32, ior: f32) -> vec3<f32> {
	let refraction_vector = refract(-v, normalize(n), 1.0 / ior);
	let model = object.model;
	let model_scale = vec3(length(model[0].xyz), length(model[1].xyz), length(model[2].xyz));
	return normalize(refraction_vector) * thickness * model_scale;
}
fn tr_apply_ior_to_roughness(roughness: f32, ior: f32) -> f32 { return roughness * clamp(ior * 2.0 - 2.0, 0.0, 1.0); }
// transmission_fragment: pos = vWorldPosition, v toward the camera, n in world space; the target's size is t4's
fn transmission_mix(vs: VsOut, normal: vec3<f32>, m: PhysicalMaterial, transmission: f32, thickness: f32) -> vec4<f32> {
	let pos = vs.world_position;
	let v = normalize(frame.camera_position.xyz - pos);
	let n = by_inverse_view(normal);
	let ray = tr_volume_ray(n, v, thickness, m.ior);
	let exit = pos + ray;
	let ndc = frame.projection * frame.view * vec4(exit, 1.0);
	var coords = ndc.xy / ndc.w;
	coords += 1.0;
	coords /= 2.0;
	let size = vec2<f32>(textureDimensions(t4, 0));
	let lod = log2(size.x) * tr_apply_ior_to_roughness(m.roughness, m.ior);
	let transmitted_light = tr_texture_bicubic(coords, lod);
	// volumeAttenuation with an infinite attenuation distance: 1
	let transmittance = m.diffuse_contribution;
	let attenuated = transmittance * transmitted_light.rgb;
	let f = environment_brdf(n, v, m.specular_color_blended, m.specular_f90, m.roughness);
	let factor = (transmittance.r + transmittance.g + transmittance.b) / 3.0;
	return vec4((1.0 - f) * attenuated, 1.0 - (1.0 - transmitted_light.a) * factor);
}
"#;

/// The module against the JS original's records (tests/traces.rs runs it): every capture of the stock draw (look
/// off) with a see-through material, listed with the cause until the device draws the transmission pass. The dumps
/// keep no transmission value (three holds it behind an accessor); a pane is known by the share the look keeps
/// (`userData.cozyGlass`) or by being a MeshPhysicalMaterial with the glass preset's numbers (ior 1.5, thickness > 0).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	let mut out = vec![];
	for (doc, name) in inputs.captures() {
		if !name.starts_with("off-") {
			continue;
		}
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let glass = cap.materials.iter().filter(|(_, m)| m.kind == "MeshPhysicalMaterial" && m.num("thickness").is_some_and(|t| t > 0.0)).count();
		if glass == 0 {
			continue;
		}
		out.push(crate::measure::CaseResult::differs(format!("{doc}/{name} ({glass} see-through materials)"), "the dump keeps no transmission value (three's accessor), so the oracle's list draws the pane without it"));
	}
	out
}
