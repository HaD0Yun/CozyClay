//! Image-based light: the environment map on lit surfaces.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/envmap_physical_pars_fragment.glsl.js 117`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/envmap_common_pars_fragment.glsl.js (roughnessToMip)`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/lights_fragment_maps.glsl.js` (with stage-finish-surface.js IBL_BANDS)
//! - `src/stage-sky.jsx (scene.environment, environmentIntensity) as data`
//!
//! Measured by: the atlas reader against three's PMREM texels on the GPU (tests/picture-surface.rs
//! `env_light_reads_three_pmrem`); the image light in pictures only through the beauty measure's bake (last level).
//!
//! three r187's PMREM is a cube map with one mip level per roughness (pmrem.rs); the light group binds it as a 2D
//! atlas (`env_map`, the padded layout made by [`upload`]) because the device's group 3 has a 2D binding there.
//! The atlas is read texel by texel (`textureLoad`) and filtered here as WebGL 2 filters a cube: bilinear across the
//! faces' edges (seamless), linear between levels.
//! `light_info.environment`: x the scene's environmentIntensity (three's envMapIntensity of a material without its
//! own map), y 1 when the scene has an environment, z the face size of level 0 (0: none uploaded, no image light).
//! `light_info.env_rotation`: three's envMapRotation (scene.environmentRotation, device.rs `env_rotation`), applied to
//! the world direction before the lookup as envmap_physical_pars_fragment does.
//! Bound (lane bind-surface): the graph's `environment` pass (graph/environment.rs) uploads the atlas and names it.

/// Level zero spans the first two rows of faces. The remaining levels
/// sit side by side below it. Allocate only the wider of the two strips,
/// including the two guard texels on each face.
fn padded(atlas: &crate::pmrem::CubeUv) -> (wgpu::Extent3d, Vec<u8>) {
	let size = atlas.size;
	let lower: u32 = (1..atlas.levels).map(|level| (size >> level) + 2).sum();
	let width = 3 * (size + 2).max(lower);
	let height = 2 * (size + 2) + if atlas.levels > 1 { size + 4 } else { 0 };
	let mut bytes = vec![0; (width * height) as usize * 8];
	let mut start = (0, 0);
	for level in 0..atlas.levels {
		let n = (size >> level) as i32;
		let stride = n as u32 + 2;
		for face in 0..6 {
			let x0 = start.0 + face % 3 * stride;
			let y0 = start.1 + face / 3 * stride;
			for y in -1..=n {
				let row = (y0 + (y + 1) as u32) * width + x0;
				for x in -1..=n {
					let Some((f, u, v)) = crate::pmrem::cube_tap(face as usize, x, y, n) else { continue };
					let [r, g, b, _] = atlas.texel(level, f as u32, u as u32, v as u32);
					let offset = (row as usize + (x + 1) as usize) * 8;
					let pixel = &mut bytes[offset..offset + 8];
					for (dst, value) in pixel.chunks_exact_mut(2).zip([r, g, b]) {
						dst.copy_from_slice(&crate::hdr::to_half(value as f64).to_le_bytes());
					}
					pixel[6..].copy_from_slice(&0x3c00u16.to_le_bytes()); // valid sample, 1.0 in f16
				}
			}
		}
		if level == 0 {
			start.1 = 2 * stride;
		} else {
			start.0 += 3 * stride;
		}
	}
	(wgpu::Extent3d { width, height, depth_or_array_layers: 1 }, bytes)
}

/// Keep the original CubeUv intact for CPU sampling. All GPU consumers,
/// including the room and user environments, use this same layout.
pub fn upload(gpu: &crate::Gpu, atlas: &crate::pmrem::CubeUv, label: &str) -> wgpu::TextureView {
	use wgpu::util::DeviceExt;
	let (size, bytes) = padded(atlas);
	let tex = gpu.device.create_texture_with_data(
		&gpu.queue,
		&wgpu::TextureDescriptor {
			label: Some(label), size, mip_level_count: 1, sample_count: 1,
			dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float,
			usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
		},
		wgpu::util::TextureDataOrder::LayerMajor,
		&bytes,
	);
	tex.create_view(&Default::default())
}

/// WGSL of `getIBLIrradiance` / `getIBLRadiance` over the PMREM atlas, and the bands' environment light.
pub const WGSL: &str = r#"
fn env_present() -> bool { return light_info.environment.y > 0.5 && light_info.environment.z > 0.5; }
fn env_size() -> f32 { return light_info.environment.z; }
// ENVMAP_MAX_LOD: log2(size) - LOD_MIN (3)
fn env_max_lod() -> f32 { return log2(env_size()) - 3.0; }
// Cube face and local coordinates share pmrem::face_uv's convention.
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
	// clamped: a direction with no number (IBL_BANDS's sideways read of a face looking straight up or down, a zero
	// vector normalized, which it weights 0) reads a texel as a GPU's cube lookup does, instead of spreading no number
	return vec3(clamp((sc / ma + 1.0) * 0.5, 0.0, 1.0), clamp((tc / ma + 1.0) * 0.5, 0.0, 1.0), face);
}
// the four taps' weights and the bilinear mix, a tap past a corner taking the mean of the other three
fn env_mix(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>, on: vec4<f32>, w: vec2<f32>) -> vec3<f32> {
	let mean = (a * on.x + b * on.y + c * on.z + d * on.w) / 3.0;
	let a2 = select(mean, a, on.x > 0.5);
	let b2 = select(mean, b, on.y > 0.5);
	let c2 = select(mean, c, on.z > 0.5);
	let d2 = select(mean, d, on.w > 0.5);
	return mix(mix(a2, b2, w.x), mix(c2, d2, w.x), w.y);
}
// CubeUv uploads a one-texel border from each neighbouring face. The
// corners have no fourth sample: alpha zero means use the other three's
// mean, in f32, before mixing. Level zero sits above the smaller levels.
fn env_level(d: vec3<f32>, level: f32) -> vec3<f32> {
	let size = i32(env_size());
	let n = size >> u32(level);
	let f = env_face_uv(d);
	let face = i32(f.z);
	let stride = n + 2;
	let x = 3 * (size - 2 * n + 2 * (i32(level) - 1));
	let start = select(vec2(0, 0), vec2(x, 2 * (size + 2)), level > 0.0);
	let origin = start + vec2(face % 3, face / 3) * stride + vec2(1);
	let p = f.xy * f32(n) - 0.5;
	let i = origin + vec2<i32>(floor(p));
	let a = textureLoad(env_map, i, 0);
	let b = textureLoad(env_map, i + vec2(1, 0), 0);
	let c = textureLoad(env_map, i + vec2(0, 1), 0);
	let e = textureLoad(env_map, i + vec2(1, 1), 0);
	return env_mix(a.rgb, b.rgb, c.rgb, e.rgb, vec4(a.w, b.w, c.w, e.w), p - floor(p));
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
	let world_normal = light_info.env_rotation * by_inverse_view(normal);
	return PI * env_level(world_normal, env_max_lod()) * light_info.environment.x;
}
fn getIBLRadiance(view_dir: vec3<f32>, normal: vec3<f32>, roughness: f32) -> vec3<f32> {
	var reflect_vec = reflect(-view_dir, normal);
	reflect_vec = normalize(mix(reflect_vec, normal, pow4(roughness)));
	reflect_vec = light_info.env_rotation * by_inverse_view(reflect_vec);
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

/// The module against the JS original's records (tests/traces.rs runs it). The dumps keep scene.environment as a
/// record without texels, so what is compared is what the scene pass is handed: for every first frame (not a pass
/// capture), the environment `pmrem::stage_environment` makes from the document's stage (dark theme, no grid view, as
/// the oracle's page) against the dump's: present or not, `environmentIntensity`, `environmentRotation`. A capture
/// with an environment is the same when its source is made and both numbers agree; one without, when none is made.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::{same_num, CaseResult};
	use cc_doc::json::Value;
	let mut out = vec![];
	for (doc, name) in inputs.captures() {
		if !name.ends_with("-f0") || name.starts_with("pass-") {
			continue;
		}
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Some(dump) = cap.dump.as_ref() else { continue };
		let case = format!("{doc}/{name}");
		let js_env = dump.scene.get("environment").is_some_and(|e| !e.is_null());
		let Ok(document) = cap.document(inputs.corpus()) else {
			out.push(CaseResult::differs(case, "no document"));
			continue;
		};
		let stage = crate::trace::active_scene(&document).and_then(|s| s.get("stage")).cloned().unwrap_or(Value::Null);
		let mine = crate::pmrem::stage_environment(&stage, false, false);
		let differs = match (&mine, js_env) {
			(None, false) => None,
			(None, true) => Some("the JS has an environment, the stage gives none".to_string()),
			(Some(_), false) => Some("the stage gives an environment, the JS has none".to_string()),
			(Some(m), true) => {
				let js_i = dump.scene.num("environmentIntensity").unwrap_or(1.0);
				let js_r: Vec<f64> = dump.scene.get("environmentRotation").and_then(|r| r.get("euler")).and_then(Value::as_arr).map(|a| a.iter().take(3).map(|x| x.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default();
				if !same_num(m.intensity as f64, js_i) && (m.intensity as f64 - js_i).abs() > 1e-6 * js_i.abs().max(1.0) {
					Some(format!("environmentIntensity {} vs {js_i}", m.intensity))
				} else if js_r.iter().zip(m.rotation).any(|(j, r)| (*j - r as f64).abs() > 1e-6) {
					Some(format!("environmentRotation {:?} vs {js_r:?}", m.rotation))
				} else {
					None
				}
			}
		};
		out.push(match differs {
			None => CaseResult::same(format!("{case} ({})", if js_env { "environment" } else { "none" })),
			Some(d) => CaseResult::differs(case, d),
		});
	}
	out
}
