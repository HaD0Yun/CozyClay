//! Shadow maps and their lookup.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/webgl/WebGLShadowMap.js 613` (which lights draw a map, the stock and the
//!   point-light face cameras, the shadow material's side, the map's depth texture with LessEqual comparison and
//!   linear filtering under PCF)
//! - `node_modules/three/src/lights/LightShadow.js`, `SpotLightShadow.js`, `PointLightShadow.js` (updateMatrices,
//!   `_updateMatrix`: the texture-space shadow matrix)
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/shadowmap_pars_fragment.glsl.js 474` (getShadow PCF, VSM,
//!   basic; getPointShadow PCF and basic; interleaved gradient noise, the Vogel disk)
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/shadowmap_pars_vertex.glsl.js 80, shadowmap_vertex` (the
//!   shadow coordinate of a fragment: the world position pushed along the world normal by normalBias, through the
//!   shadow matrix; a point light's coordinate is the world position minus the light's)
//! - `src/soft-shadows.js 37 (installSoftShadows)`: past radius 1 the PCF filter takes 16 taps of the same disk
//! - `src/stage-finish-surface.js` SHADOW / NOISE / KERNEL patches (the toon look's shadow cut): under COZY_BANDS the
//!   shadow is cut by smoothstep(0.42, 0.58), the disk is not rotated, the radius is held to 1..2 texels. The surface
//!   look (picture-surface) passes `bands`.
//!
//! Measured by: the shadow camera and matrix of every light after each dump's draw (`after.shadows`; the key's fit is
//! `shadow_fit`), and pictures.
use crate::lights::{object_light_rec, LightRec};
use crate::measure::{first_num_diff, CaseResult};
use crate::order::{mul, M};
use crate::shadow_fit::{invert, ortho_projection, shadow_matrix};
use cc_doc::json::Value;

/// WGSL of the shadow lookup the lit shader calls and of the shadow pass's vertex stage. Written against the group 3
/// of `device::LIGHTS_PRELUDE`: `shadow_maps` (a depth array, one layer per 2D map, six per point light in the face
/// order of WebGLShadowMap `_cubeDirections`), `shadow_sampler` (LessEqual comparison, linear: three's hardware PCF),
/// `shadows[i]` (`ShadowRec`: matrix; bias, normal bias, radius, map size; intensity, blur samples, near, far).
/// `frag` is the fragment's `@builtin(position).xy` (GL's gl_FragCoord.xy, device.rs row order).
pub const WGSL: &str = r#"
const SHADOW_PI2: f32 = 6.283185307179586;
const SOFT_SHADOW_TAPS: i32 = 16;

// shadowmap_vertex: the shadow coordinate of a 2D map (directional, spot), from the world position and normal
fn shadow_coord(i: i32, world_position: vec3<f32>, world_normal: vec3<f32>) -> vec4<f32> {
	let s = shadows[i];
	return s.matrix * vec4(world_position + world_normal * s.params.y, 1.0);
}
// a point light's: the vector from the light to the (pushed) fragment (the matrix is the light's -position)
fn point_shadow_coord(i: i32, world_position: vec3<f32>, world_normal: vec3<f32>) -> vec4<f32> {
	return shadow_coord(i, world_position, world_normal);
}

fn interleaved_gradient_noise(p: vec2<f32>) -> f32 {
	return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}
fn vogel_disk_sample(sample_index: i32, samples_count: i32, phi: f32) -> vec2<f32> {
	let golden_angle = 2.399963229728653;
	let r = sqrt((f32(sample_index) + 0.5) / f32(samples_count));
	let theta = f32(sample_index) * golden_angle + phi;
	return vec2(cos(theta), sin(theta)) * r;
}
fn shadow_tap(layer: i32, uv: vec2<f32>, z: f32) -> f32 {
	return textureSampleCompareLevel(shadow_maps, shadow_sampler, uv, layer, z);
}

// getShadow (PCF) with the soft-shadows patch and the toon look's cut (bands)
fn get_shadow(layer: i32, map_size: vec2<f32>, intensity: f32, bias: f32, radius_in: f32, coord_in: vec4<f32>, frag: vec2<f32>, bands: bool) -> f32 {
	var shadow = 1.0;
	var c = coord_in.xyz / coord_in.w;
	c.z = c.z + bias;
	let in_frustum = c.x >= 0.0 && c.x <= 1.0 && c.y >= 0.0 && c.y <= 1.0;
	if (in_frustum && c.z <= 1.0) {
		let texel_size = vec2(1.0) / map_size;
		var shadow_radius = radius_in;
		if (bands) { shadow_radius = clamp(shadow_radius, 1.0, 2.0); }
		let radius = shadow_radius * texel_size;
		var phi = 0.0;
		if (!bands) { phi = interleaved_gradient_noise(frag) * SHADOW_PI2; }
		if (shadow_radius <= 1.0) {
			shadow = (shadow_tap(layer, c.xy + vogel_disk_sample(0, 5, phi) * radius, c.z)
				+ shadow_tap(layer, c.xy + vogel_disk_sample(1, 5, phi) * radius, c.z)
				+ shadow_tap(layer, c.xy + vogel_disk_sample(2, 5, phi) * radius, c.z)
				+ shadow_tap(layer, c.xy + vogel_disk_sample(3, 5, phi) * radius, c.z)
				+ shadow_tap(layer, c.xy + vogel_disk_sample(4, 5, phi) * radius, c.z)) * 0.2;
		} else {
			shadow = 0.0;
			for (var i = 0; i < SOFT_SHADOW_TAPS; i = i + 1) {
				shadow = shadow + shadow_tap(layer, c.xy + vogel_disk_sample(i, SOFT_SHADOW_TAPS, phi) * radius, c.z);
			}
			shadow = shadow / f32(SOFT_SHADOW_TAPS);
		}
	}
	if (bands) { shadow = smoothstep(0.42, 0.58, shadow); }
	return mix(1.0, shadow, intensity);
}

// getShadow (basic): one comparison at the texel, no filter (step(z, depth))
fn get_shadow_basic(layer: i32, intensity: f32, bias: f32, coord_in: vec4<f32>, bands: bool) -> f32 {
	var shadow = 1.0;
	var c = coord_in.xyz / coord_in.w;
	c.z = c.z + bias;
	if (c.x >= 0.0 && c.x <= 1.0 && c.y >= 0.0 && c.y <= 1.0 && c.z <= 1.0) {
		let size = vec2<f32>(textureDimensions(shadow_maps));
		let texel = vec2<i32>(clamp(c.xy * size, vec2(0.0), size - 1.0));
		let depth = textureLoad(shadow_maps, texel, layer, 0);
		shadow = step(c.z, depth);
	}
	if (bands) { shadow = smoothstep(0.42, 0.58, shadow); }
	return mix(1.0, shadow, intensity);
}

// getShadow (VSM) of a mean and its spread (the blurred moments map's rg at the coordinate)
fn get_shadow_vsm(intensity: f32, bias: f32, coord_in: vec4<f32>, distribution: vec2<f32>, bands: bool) -> f32 {
	var shadow = 1.0;
	var c = coord_in.xyz / coord_in.w;
	c.z = c.z + bias;
	if (c.x >= 0.0 && c.x <= 1.0 && c.y >= 0.0 && c.y <= 1.0 && c.z <= 1.0) {
		let mean = distribution.x;
		var variance = distribution.y * distribution.y;
		let hard_shadow = step(c.z, mean);
		if (hard_shadow == 1.0) {
			shadow = 1.0;
		} else {
			variance = max(variance, 0.0000001);
			let d = c.z - mean;
			var p_max = variance / (variance + d * d);
			p_max = clamp((p_max - 0.3) / 0.65, 0.0, 1.0);
			shadow = max(hard_shadow, p_max);
		}
	}
	if (bands) { shadow = smoothstep(0.42, 0.58, shadow); }
	return mix(1.0, shadow, intensity);
}

// a cube direction's face (WebGLShadowMap _cubeDirections order: +x, -x, +y, -y, +z, -z) and its uv, as a cube
// sampler picks them
fn cube_face_uv(d: vec3<f32>) -> vec3<f32> {
	let a = abs(d);
	var face = 0.0;
	var uv = vec2(0.0);
	if (a.x >= a.y && a.x >= a.z) {
		if (d.x > 0.0) { face = 0.0; uv = vec2(-d.z, -d.y) / a.x; } else { face = 1.0; uv = vec2(d.z, -d.y) / a.x; }
	} else if (a.y >= a.z) {
		if (d.y > 0.0) { face = 2.0; uv = vec2(d.x, d.z) / a.y; } else { face = 3.0; uv = vec2(d.x, -d.z) / a.y; }
	} else {
		if (d.z > 0.0) { face = 4.0; uv = vec2(d.x, -d.y) / a.z; } else { face = 5.0; uv = vec2(-d.x, -d.y) / a.z; }
	}
	return vec3(uv * 0.5 + 0.5, face);
}
fn point_tap(layer: i32, d: vec3<f32>, z: f32) -> f32 {
	let f = cube_face_uv(d);
	return textureSampleCompareLevel(shadow_maps, shadow_sampler, f.xy, layer + i32(f.z), z);
}

// getPointShadow (PCF): five Vogel taps around the direction, each compared at the depth its face stores
fn get_point_shadow(layer: i32, map_size: vec2<f32>, intensity: f32, bias: f32, shadow_radius: f32, coord: vec4<f32>, near: f32, far: f32, frag: vec2<f32>, bands: bool) -> f32 {
	var shadow = 1.0;
	let light_to_position = coord.xyz;
	let bd3d = normalize(light_to_position);
	let abs_vec = abs(light_to_position);
	let view_space_z = max(max(abs_vec.x, abs_vec.y), abs_vec.z);
	if (view_space_z - far <= 0.0 && view_space_z - near >= 0.0) {
		let light_distance = length(light_to_position);
		let depth_range = far - near;
		let depth_a = far / depth_range + bias;
		let depth_b = -near * far / (depth_range * light_distance);
		let texel_size = shadow_radius / map_size.x;
		let abs_dir = abs(bd3d);
		var tangent = vec3(1.0, 0.0, 0.0);
		if (abs_dir.x > abs_dir.z) { tangent = vec3(0.0, 1.0, 0.0); }
		tangent = normalize(cross(bd3d, tangent));
		let bitangent = cross(bd3d, tangent);
		var phi = 0.0;
		if (!bands) { phi = interleaved_gradient_noise(frag) * SHADOW_PI2; }
		shadow = 0.0;
		for (var i = 0; i < 5; i = i + 1) {
			let offset = vogel_disk_sample(i, 5, phi);
			let direction = bd3d + (tangent * offset.x + bitangent * offset.y) * texel_size;
			let abs_direction = abs(direction);
			let dp = depth_a + depth_b / max(max(abs_direction.x, abs_direction.y), abs_direction.z);
			shadow = shadow + point_tap(layer, direction, dp);
		}
		shadow = shadow * 0.2;
	}
	if (bands) { shadow = smoothstep(0.42, 0.58, shadow); }
	return mix(1.0, shadow, intensity);
}

// the shadow pass: the caster's world position through the shadow camera (shadow_view_projection), into the map
struct ShadowPass { view_projection: mat4x4<f32> }
fn shadow_pass_position(view_projection: mat4x4<f32>, model: mat4x4<f32>, position: vec3<f32>) -> vec4<f32> {
	let clip = view_projection * model * vec4(position, 1.0);
	// three's NDC z (-1..1) to the depth range 0..1, rows in GL order as the device draws (device.rs)
	return vec4(clip.x, -clip.y, (clip.z + clip.w) * 0.5, clip.w);
}
"#;

/// three's `PerspectiveCamera.updateProjectionMatrix` (zoom 1, no view, film offset 0).
pub fn perspective_projection(fov_deg: f64, aspect: f64, near: f64, far: f64) -> M {
	let top = near * (std::f64::consts::PI / 180.0 * 0.5 * fov_deg).tan();
	let height = 2.0 * top;
	let width = aspect * height;
	let left = -0.5 * width;
	let (right, bottom) = (left + width, top - height);
	let x = 2.0 * near / (right - left);
	let y = 2.0 * near / (top - bottom);
	let a = (right + left) / (right - left);
	let b = (top + bottom) / (top - bottom);
	let c = -(far + near) / (far - near);
	let d = (-2.0 * far * near) / (far - near);
	[x, 0.0, 0.0, 0.0, 0.0, y, 0.0, 0.0, a, b, c, -1.0, 0.0, 0.0, d, 0.0]
}

/// three's camera `lookAt` with its own `up`, then `updateMatrixWorld`: (world, world inverse).
pub fn look_at_up(eye: [f64; 3], target: [f64; 3], up: [f64; 3]) -> (M, M) {
	let norm = |a: [f64; 3]| {
		let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
		let r = 1.0 / if l == 0.0 { 1.0 } else { l };
		a.map(|x| x * r)
	};
	let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
	let len2 = |a: [f64; 3]| a[0] * a[0] + a[1] * a[1] + a[2] * a[2];
	let mut z = [eye[0] - target[0], eye[1] - target[1], eye[2] - target[2]];
	if len2(z) == 0.0 {
		z[2] = 1.0;
	}
	z = norm(z);
	let mut x = cross(up, z);
	if len2(x) == 0.0 {
		if up[2].abs() == 1.0 {
			z[0] += 0.0001;
		} else {
			z[2] += 0.0001;
		}
		z = norm(z);
		x = cross(up, z);
	}
	x = norm(x);
	let y = cross(z, x);
	let q = crate::shadow_fit::quat_from_rotation(&[x[0], x[1], x[2], y[0], y[1], y[2], z[0], z[1], z[2]]);
	let (qx, qy, qz, qw) = (q[0], q[1], q[2], q[3]);
	let (x2, y2, z2) = (qx + qx, qy + qy, qz + qz);
	let (xx, xy, xz) = (qx * x2, qx * y2, qx * z2);
	let (yy, yz, zz) = (qy * y2, qy * z2, qz * z2);
	let (wx, wy, wz) = (qw * x2, qw * y2, qw * z2);
	let world = [1.0 - (yy + zz), xy + wz, xz - wy, 0.0, xy - wz, 1.0 - (xx + zz), yz + wx, 0.0, xz + wy, yz - wx, 1.0 - (xx + yy), 0.0, eye[0], eye[1], eye[2], 1.0];
	(world, invert(&world))
}

const CUBE_DIRECTIONS: [[f64; 3]; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
const CUBE_UPS: [[f64; 3]; 6] = [[0.0, -1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0], [0.0, -1.0, 0.0]];

/// One shadow camera as three leaves it after a draw: projection, view (matrixWorldInverse) and the shadow matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowCam {
	pub projection: M,
	pub view: M,
	pub matrix: M,
	/// a point light's six faces (view-projection of each, in `_cubeDirections` order); empty otherwise
	pub faces: Vec<M>,
}

const IDENTITY: M = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// The shadow camera of a light record after a draw (`WebGLShadowMap.render`): a light that casts takes its
/// updateMatrices (a spot's cone and distance, a directional light's box toward its target, a point light's six faces,
/// the last one left in the camera); one that does not keeps its stock camera and identity matrices. The stage key is
/// fitted per draw instead (`shadow_fit::fit_key_shadow`).
pub fn shadow_camera(r: &LightRec) -> ShadowCam {
	let s = r.shadow.clone().unwrap_or_else(|| crate::lights::ShadowRec { map_size: 512.0, bias: 0.0, normal_bias: 0.0, radius: 1.0, ortho: Some([-5.0, 5.0, 5.0, -5.0]), near: 0.5, far: 500.0, fov: None });
	let stock_projection = match r.kind {
		"DirectionalLight" => {
			let o = s.ortho.unwrap_or([-5.0, 5.0, 5.0, -5.0]);
			ortho_projection(o[0], o[1], o[2], o[3], s.near, s.far)
		}
		"PointLight" => perspective_projection(90.0, 1.0, s.near, s.far),
		_ => perspective_projection(s.fov.unwrap_or(50.0), 1.0, s.near, s.far),
	};
	if !r.cast_shadow {
		return ShadowCam { projection: stock_projection, view: IDENTITY, matrix: IDENTITY, faces: vec![] };
	}
	match r.kind {
		"PointLight" => {
			let far = r.distance.filter(|d| *d != 0.0).unwrap_or(s.far);
			let projection = perspective_projection(90.0, 1.0, s.near, far);
			let p = r.position;
			let mut faces = vec![];
			let mut view = IDENTITY;
			for f in 0..6 {
				let t = [p[0] + CUBE_DIRECTIONS[f][0], p[1] + CUBE_DIRECTIONS[f][1], p[2] + CUBE_DIRECTIONS[f][2]];
				view = look_at_up(p, t, CUBE_UPS[f]).1;
				faces.push(mul(&projection, &view));
			}
			let matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -p[0], -p[1], -p[2], 1.0];
			ShadowCam { projection, view, matrix, faces }
		}
		_ => {
			let view = look_at_up(r.position, r.target.unwrap_or([0.0; 3]), [0.0, 1.0, 0.0]).1;
			ShadowCam { projection: stock_projection, view, matrix: shadow_matrix(&stock_projection, &view), faces: vec![] }
		}
	}
}

/// The `ShadowRec`s of `device::LIGHTS_PRELUDE` for the casting lights, in three's order (the order
/// `device::light_records` numbers them): matrix, (bias, normal bias, radius, map size), (intensity 1, blur samples 8,
/// near, far). The key's camera comes from its fit.
pub fn shadow_records(casting: &[(ShadowCam, crate::lights::ShadowRec)]) -> Vec<u8> {
	let mut out = Vec::with_capacity(casting.len().max(1) * 96);
	for (cam, s) in casting {
		for x in cam.matrix {
			out.extend_from_slice(&(x as f32).to_le_bytes());
		}
		for x in [s.bias, s.normal_bias, s.radius, s.map_size, 1.0, 8.0, s.near, s.far] {
			out.extend_from_slice(&(x as f32).to_le_bytes());
		}
	}
	if out.is_empty() {
		out.resize(96, 0);
	}
	out
}

/// The module against the JS original's records (tests/traces.rs runs it): every light's shadow camera and matrix
/// after each dump's draw, except the stage key's (`shadow_fit`).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let mut out = vec![];
	let mut docs: std::collections::HashMap<String, Value> = Default::default();
	for (doc, name) in inputs.captures() {
		let cap = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(format!("{doc}/{name}"), e));
				continue;
			}
		};
		let Some(dump) = &cap.dump else { continue };
		let document = docs.entry(doc.clone()).or_insert_with(|| cap.document(inputs.corpus()).unwrap_or(Value::Null));
		let scene = crate::trace::active_scene(document).cloned().unwrap_or(Value::Null);
		let stage = scene.get("stage").cloned().unwrap_or(Value::Null);
		let fps = scene.path(&["shotDocument", "fps"]).and_then(Value::as_f64).unwrap_or(24.0);
		let recs = crate::lights::stage_light_recs(&stage, crate::lights::theme_of(dump), false);
		let records = crate::lights::drawn_records_of(document);
		let key = crate::shadow_fit::key_light_node(dump).map(|n| n.id);
		let mut fills = recs.iter().filter(|r| r.role == "fill");
		for node in dump.nodes.iter().filter(|n| n.light.is_some() && n.light.as_ref().unwrap().get("shadow").is_some()) {
			if Some(node.id) == key {
				continue;
			}
			let Some(after) = crate::shadow_fit::after_shadows(&cap, node.id) else { continue };
			let case = format!("{doc}/{name} shadow of light {} {}", node.id, node.kind);
			let rec = match &node.owner {
				crate::trace::Owner::None => fills.next().cloned(),
				crate::trace::Owner::Object(id) => records.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id.as_str())).and_then(|o| {
					let aim = o.path(&["light", "aim", "id"]).and_then(Value::as_str);
					let aimed = aim.and_then(|a| crate::lights::aim_target_of(dump, &records, a));
					object_light_rec(o, &node.matrix_world, cap.frame as f64, 1.0, fps, aimed)
				}),
				_ => None,
			};
			let Some(rec) = rec else {
				out.push(CaseResult::differs(case, "no light record for this node"));
				continue;
			};
			// a light under a hidden group (a take's visibility) is not in the draw: three draws no map for it and its
			// shadow camera keeps what it held (the dump's camera; view and matrix as never drawn)
			let cam = if node.shown {
				shadow_camera(&rec)
			} else {
				let c = node.light.as_ref().and_then(|l| l.raw.path(&["shadow", "camera"]).cloned()).unwrap_or(Value::Null);
				let g = |k: &str| c.get(k).and_then(Value::as_f64).unwrap_or(0.0);
				let projection = if c.get("type").and_then(Value::as_str) == Some("OrthographicCamera") { ortho_projection(g("left"), g("right"), g("top"), g("bottom"), g("near"), g("far")) } else { perspective_projection(g("fov"), g("aspect"), g("near"), g("far")) };
				// never drawn (identity), or drawn at an earlier frame from where it stands now (its last face's camera)
				let drawn = shadow_camera(&rec);
				let js_view = crate::trace::nums(after.get("view"));
				let earlier = first_num_diff(&drawn.view, &js_view).is_none();
				if earlier {
					ShadowCam { projection, view: drawn.view, matrix: drawn.matrix, faces: vec![] }
				} else {
					ShadowCam { projection, view: IDENTITY, matrix: IDENTITY, faces: vec![] }
				}
			};
			let mut why = None;
			for (k, mine) in [("projection", cam.projection), ("view", cam.view), ("matrix", cam.matrix)] {
				if let Some(d) = first_num_diff(&mine, &crate::trace::nums(after.get(k))) {
					let aim = rec.object.as_ref().and_then(|id| records.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))).and_then(|o| o.path(&["light", "aim", "id"]).and_then(Value::as_str).map(String::from));
					why = Some(match aim {
						Some(a) if k != "projection" && crate::lights::aim_target_of(dump, &records, &a).is_none() => format!("{k} {d} (aim at {a} not resolved from the dump)"),
						_ => format!("{k} {d}"),
					});
					break;
				}
			}
			out.push(CaseResult { case, differs: why });
		}
	}
	out
}
