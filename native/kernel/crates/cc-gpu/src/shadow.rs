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

/// WGSL of the shadow lookup the lit shader calls (`cozy_light_shadow`, lit.rs SHADOW_HOOK). Written against the group
/// 3 of `device::LIGHTS_PRELUDE`: `shadow_maps` (a depth array; each shadow's map a tile of its own layers, a point
/// light's six faces six tiles in the face order of WebGLShadowMap `_cubeDirections`: `shadow_atlas`),
/// `shadow_sampler` (LessEqual comparison, linear: three's hardware PCF), `shadows[i]` (`ShadowRec`: matrix; bias,
/// normal bias, radius, map size; intensity, first layer (the field `blur samples` of the prelude: VSM is not drawn,
/// port/bind-shadow.md), near, far). The `layer` / `si` argument of the lookups is the shadow index. `frag` is the
/// fragment's GL gl_FragCoord.xy (device.rs row order).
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
// Where a shadow's map lies in the array (graph/shadow_maps.rs lays them out): the array's layers are as wide as the
// widest map of the draw; a map of `size` texels takes a tile of a layer, a light's faces (one, or six for a point
// light) the tiles of its own layers from `first`, row by row. `face` and the map's uv in, the array's uv and layer out;
// the uv is held half a texel inside the tile, as three's clamp to edge holds a tap at the map's border texel.
fn shadow_atlas(i: i32, face: i32, uv: vec2<f32>) -> vec3<f32> {
	let s = shadows[i];
	let full = f32(textureDimensions(shadow_maps).x);
	let size = clamp(s.params.w, 1.0, full);
	let per_row = max(1, i32(floor(full / size)));
	let per_layer = per_row * per_row;
	let layer = clamp(i32(s.params2.y) + face / per_layer, 0, i32(textureNumLayers(shadow_maps)) - 1);
	let tile = face % per_layer;
	let at = vec2<f32>(f32(tile % per_row), f32(tile / per_row));
	let held = clamp(uv, vec2(0.5 / size), vec2(1.0 - 0.5 / size));
	return vec3((at + held) * (size / full), f32(layer));
}
fn shadow_tap(i: i32, uv: vec2<f32>, z: f32) -> f32 {
	let a = shadow_atlas(i, 0, uv);
	return textureSampleCompareLevel(shadow_maps, shadow_sampler, a.xy, i32(a.z), z);
}

// getShadow (PCF) with the soft-shadows patch and the toon look's cut (bands)
fn get_shadow(si: i32, map_size: vec2<f32>, intensity: f32, bias: f32, radius_in: f32, coord_in: vec4<f32>, frag: vec2<f32>, bands: bool) -> f32 {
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
			shadow = (shadow_tap(si, c.xy + vogel_disk_sample(0, 5, phi) * radius, c.z)
				+ shadow_tap(si, c.xy + vogel_disk_sample(1, 5, phi) * radius, c.z)
				+ shadow_tap(si, c.xy + vogel_disk_sample(2, 5, phi) * radius, c.z)
				+ shadow_tap(si, c.xy + vogel_disk_sample(3, 5, phi) * radius, c.z)
				+ shadow_tap(si, c.xy + vogel_disk_sample(4, 5, phi) * radius, c.z)) * 0.2;
		} else {
			shadow = 0.0;
			for (var i = 0; i < SOFT_SHADOW_TAPS; i = i + 1) {
				shadow = shadow + shadow_tap(si, c.xy + vogel_disk_sample(i, SOFT_SHADOW_TAPS, phi) * radius, c.z);
			}
			shadow = shadow / f32(SOFT_SHADOW_TAPS);
		}
	}
	if (bands) { shadow = smoothstep(0.42, 0.58, shadow); }
	return mix(1.0, shadow, intensity);
}

// getShadow (basic): one comparison at the texel, no filter (step(z, depth))
fn get_shadow_basic(si: i32, intensity: f32, bias: f32, coord_in: vec4<f32>, bands: bool) -> f32 {
	var shadow = 1.0;
	var c = coord_in.xyz / coord_in.w;
	c.z = c.z + bias;
	if (c.x >= 0.0 && c.x <= 1.0 && c.y >= 0.0 && c.y <= 1.0 && c.z <= 1.0) {
		let a = shadow_atlas(si, 0, c.xy);
		let size = vec2<f32>(textureDimensions(shadow_maps));
		let texel = vec2<i32>(clamp(a.xy * size, vec2(0.0), size - 1.0));
		let depth = textureLoad(shadow_maps, texel, i32(a.z), 0);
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
fn point_tap(i: i32, d: vec3<f32>, z: f32) -> f32 {
	let f = cube_face_uv(d);
	let a = shadow_atlas(i, i32(f.z), f.xy);
	return textureSampleCompareLevel(shadow_maps, shadow_sampler, a.xy, i32(a.z), z);
}

// getPointShadow (PCF): five Vogel taps around the direction, each compared at the depth its face stores
fn get_point_shadow(si: i32, map_size: vec2<f32>, intensity: f32, bias: f32, shadow_radius: f32, coord: vec4<f32>, near: f32, far: f32, frag: vec2<f32>, bands: bool) -> f32 {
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
			shadow = shadow + point_tap(si, direction, dp);
		}
		shadow = shadow * 0.2;
	}
	if (bands) { shadow = smoothstep(0.42, 0.58, shadow); }
	return mix(1.0, shadow, intensity);
}

// The lit program's shadow of light `shadow_index` (lit.rs SHADOW_HOOK): three's lights_fragment_begin,
// `directLight.color *= ( directLight.visible && receiveShadow ) ? getShadow(...) : 1.0` with the PCF filter (the
// page's shadowMap.type; PCFSoftShadowMap falls back to it in r187), the shadow coordinate of shadowmap_vertex.
// receiveShadow: an object the device marks with `object.flags.y` = 1 (its item's `receive_shadow` false) takes no
// shadow. device.rs still writes 0 for every item until the device change of port/bind-shadow.md (lane dev-shadow)
// is applied. gl_FragCoord.xy (the noise's rotation) is the pixel centre the world position projects to.
fn cozy_light_shadow(shadow_index: i32, kind: u32, world_position: vec3<f32>, world_normal: vec3<f32>, bands: bool) -> f32 {
	if (object.flags.y == 1u) { return 1.0; }
	let s = shadows[shadow_index];
	// no map drawn for this shadow (the look's shadows off, or the pass off): three compiles no lookup (USE_SHADOWMAP
	// unset). The device's stand-in record is zero; read as "no map" here, not through NaN compares a fast-math
	// compiler may fold.
	if (s.params.w <= 0.0) { return 1.0; }
	let clip = frame.projection * frame.view * vec4(world_position, 1.0);
	let frag = floor((clip.xy / clip.w * 0.5 + 0.5) * frame.viewport.xy) + 0.5;
	let coord = shadow_coord(shadow_index, world_position, world_normal);
	if (kind == 3u) {
		return get_point_shadow(shadow_index, vec2(s.params.w), s.params2.x, s.params.x, s.params.z, coord, s.params2.z, s.params2.w, frag, bands);
	}
	return get_shadow(shadow_index, vec2(s.params.w), s.params2.x, s.params.x, s.params.z, coord, frag, bands);
}
"#;

/// WGSL of the shadow pass (graph/shadow_maps.rs): three's MeshDepthMaterial (and MeshDistanceMaterial with a cube
/// depth texture: only the depth is kept) through one shadow camera face: the caster's position by its model-view
/// (shadow camera view times matrixWorld, made in f64 as JS) and the camera's projection into the map, NDC z -1..1 to
/// the depth range 0..1 and rows in GL's order as the device draws (device.rs "Row order"); a map with alphaTest
/// discards (alphatest_fragment on map_fragment, the depth material's own opacity 1).
pub const DEPTH_WGSL: &str = r#"
struct DepthDraw {
	model_view: mat4x4<f32>,
	projection: mat4x4<f32>,
	uv0: vec4<f32>,
	uv1: vec4<f32>,
	uv2: vec4<f32>,
	// x alphaTest, y has a map
	p: vec4<f32>,
}
@group(0) @binding(0) var<uniform> draw: DepthDraw;
@group(1) @binding(0) var map: texture_2d<f32>;
@group(1) @binding(1) var map_sampler: sampler;
struct DepthOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs_depth(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>) -> DepthOut {
	var o: DepthOut;
	let clip = draw.projection * (draw.model_view * vec4(position, 1.0));
	o.clip = vec4(clip.x, -clip.y, (clip.z + clip.w) * 0.5, clip.w);
	o.uv = (mat3x3<f32>(draw.uv0.xyz, draw.uv1.xyz, draw.uv2.xyz) * vec3(uv, 1.0)).xy;
	return o;
}
@fragment fn fs_depth(v: DepthOut) {
	if (draw.p.y > 0.5 && draw.p.x > 0.0) {
		if (textureSample(map, map_sampler, v.uv).a < draw.p.x) { discard; }
	}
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

/// The `ShadowRec`s of `device::LIGHTS_PRELUDE` for the casting lights of a draw, in three's order (the order
/// `device::light_records` numbers them): matrix, (bias, normal bias, radius, map size), (intensity, first layer of the
/// map in the array, near, far). The key's camera and settings come from its fit.
pub fn shadow_records(casting: &[Casting]) -> Vec<u8> {
	let mut out = Vec::with_capacity(casting.len().max(1) * 96);
	for c in casting {
		for x in c.cam.matrix {
			out.extend_from_slice(&(x as f32).to_le_bytes());
		}
		let s = &c.rec;
		for x in [s.bias, s.normal_bias, s.radius, s.map_size, c.intensity, c.first_layer as f64, s.near, s.far] {
			out.extend_from_slice(&(x as f32).to_le_bytes());
		}
	}
	if out.is_empty() {
		out.resize(96, 0);
	}
	out
}

// ---------------------------------------------------------------------------------------------------------------
// The casting lights of a draw list (WebGLShadowMap.render's loop over the shadow-casting lights)

/// One casting light of a draw: its shadow camera (the faces it draws), its settings as the lookup reads them, where
/// its map lies in the array (`shadow_atlas`).
#[derive(Debug, Clone)]
pub struct Casting {
	/// Index into `DrawList::lights`.
	pub light: usize,
	/// 2 directional, 3 point, 4 spot (the kinds of `LightRec.kind` in `LIGHTS_PRELUDE`)
	pub kind: u32,
	pub cam: ShadowCam,
	/// map size, bias, normal bias, radius, near, far after the draw's updateMatrices (the key's fit)
	pub rec: crate::lights::ShadowRec,
	/// `LightShadow.intensity` (1 unless the list's `ext.light_shadows` names it)
	pub intensity: f64,
	/// The first layer of its tiles.
	pub first_layer: u32,
	/// The faces it draws, each a view-projection pair (view = the face camera's matrixWorldInverse).
	pub faces: Vec<(M, M)>,
	/// Whether this is the stage key, fitted to the set (stage-shadow-fit.js followSet).
	pub fitted: bool,
}

/// The array the casting lights' maps lie in: its width (the widest map) and layer count.
pub fn atlas_layout(casting: &mut [Casting]) -> (u32, u32) {
	let full = casting.iter().map(|c| c.rec.map_size as u32).max().unwrap_or(1).max(1);
	let mut next = 0u32;
	for c in casting.iter_mut() {
		let size = (c.rec.map_size as u32).clamp(1, full);
		let per_row = (full / size).max(1);
		let faces = c.faces.len().max(1) as u32;
		c.first_layer = next;
		next += faces.div_ceil(per_row * per_row);
	}
	(full, next.max(1))
}

/// Where face `face` of a casting light's map lies: layer and the tile's texel origin and size.
pub fn tile_of(c: &Casting, full: u32, face: u32) -> (u32, u32, u32, u32) {
	let size = (c.rec.map_size as u32).clamp(1, full);
	let per_row = (full / size).max(1);
	let per_layer = per_row * per_row;
	let tile = face % per_layer;
	(c.first_layer + face / per_layer, (tile % per_row) * size, (tile / per_row) * size, size)
}

/// The light record `shadow_camera` reads, from a list's light (positions are the list's f32 numbers).
fn rec_of(light: &crate::frame::Light) -> Option<LightRec> {
	use crate::frame::Light;
	let f = |v: [f32; 3]| v.map(|x| x as f64);
	let sh = |s: &crate::frame::Shadow| crate::lights::ShadowRec {
		map_size: s.map_size as f64,
		bias: s.bias as f64,
		normal_bias: s.normal_bias as f64,
		radius: s.radius as f64,
		ortho: Some(s.ortho.map(|x| x as f64)),
		near: s.near as f64,
		far: s.far as f64,
		fov: None,
	};
	let mut r = LightRec { kind: "", color: [1.0; 3], intensity: 1.0, ground: None, position: [0.0; 3], target: None, distance: None, decay: None, angle: None, penumbra: None, cast_shadow: true, shadow: None, role: "", object: None };
	match light {
		Light::Directional { position, target, shadow: Some(s), .. } => {
			r.kind = "DirectionalLight";
			r.position = f(*position);
			r.target = Some(f(*target));
			r.shadow = Some(sh(s));
		}
		Light::Point { position, distance, shadow: Some(s), .. } => {
			r.kind = "PointLight";
			r.position = f(*position);
			r.distance = Some(*distance as f64);
			r.shadow = Some(sh(s));
		}
		Light::Spot { position, target, distance, angle, shadow: Some(s), .. } => {
			r.kind = "SpotLight";
			r.position = f(*position);
			r.target = Some(f(*target));
			r.distance = Some(*distance as f64);
			r.angle = Some(*angle as f64);
			// SpotLightShadow.updateMatrices: fov from the cone (focus 1), aspect of the map (square), far from the
			// light's distance or the camera's
			let mut s = sh(s);
			s.fov = Some(180.0 / std::f64::consts::PI * 2.0 * *angle as f64 * 1.0);
			if *distance != 0.0 {
				s.far = *distance as f64;
			}
			r.shadow = Some(s);
		}
		_ => return None,
	}
	Some(r)
}

/// The key's box sizes are the ladder of stage-shadow-fit.js: a box of one of them was left by a fit (its radius and
/// normal bias are the fit's); any other is the stock box a key has before its first draw (its radius and normal bias
/// are still the look's, the userData).
fn fitted_width(width: f64) -> Option<f64> {
	[14.0, 16.0, 20.0, 24.0, 28.0, 32.0, 40.0, 48.0, 60.0].iter().map(|h| 2.0 * h).find(|w| (w - width).abs() <= 1e-3 * w)
}

/// The draw's camera and shadow casters as stage-shadow-fit.js reads them, from a draw list: a mesh item that casts
/// (shown, on the list's layer) is a caster with its geometry's bounding sphere in the world (an instanced item: the
/// union of its instances'). A skinned figure in a list is already posed (no bones): its posed mesh's sphere.
pub fn list_fit_inputs(list: &crate::frame::DrawList) -> (crate::shadow_fit::FitCamera, Vec<crate::shadow_fit::Caster>) {
	use crate::frame::{Layer, Projection, Topology};
	use crate::order::m64;
	use crate::shadow_fit::{sphere_apply, Caster, FitCamera};
	let world = m64(&list.camera.world);
	let (perspective, far) = match list.camera.projection {
		Projection::Perspective { far, .. } => (true, far as f64),
		Projection::Orthographic { far, .. } => (false, far as f64),
	};
	let camera = FitCamera { perspective, world, world_inverse: invert(&world), projection: crate::order::projection_matrix(&list.camera.projection), far, layers: 1 };
	let mut spheres: Vec<Option<Option<([f64; 3], f64)>>> = vec![None; list.meshes.len()];
	let mut casters = vec![];
	let panes = panes_cast(list);
	for (i, item) in list.items.iter().enumerate() {
		if !item.visible || !casts(list, item, panes) || !(item.layer == Layer::Both || item.layer == list.layer) {
			continue;
		}
		let Some(mesh) = list.meshes.get(item.mesh.0 as usize) else { continue };
		if mesh.topology.unwrap_or(Topology::Triangles) != Topology::Triangles || is_sprite(list, item) {
			continue;
		}
		// sphere_of over the positions: the same sums as order::bounding_sphere, measured once per content while a
		// frame is open (kept.rs)
		let local = *spheres[item.mesh.0 as usize].get_or_insert_with(|| (!mesh.positions.is_empty()).then(|| crate::kept::sphere(list, item.mesh.0 as usize, crate::order::bounding_sphere)));
		let Some(local) = local else { continue };
		let model = m64(&item.transform);
		let sphere = match list.ext.instances.iter().find(|x| x.item == i && !x.matrices.is_empty()) {
			Some(inst) => {
				let mut s: Option<([f64; 3], f64)> = None;
				for m in inst.matrices.iter().take(inst.count as usize) {
					s = Some(crate::shadow_fit::sphere_union(s, sphere_apply(local, &m64(m))));
				}
				match s {
					Some(s) => sphere_apply(s, &model),
					None => continue,
				}
			}
			None => sphere_apply(local, &model),
		};
		if sphere.1.is_finite() {
			casters.push(Caster { centre: sphere.0, radius: sphere.1, layers: 1 });
		}
	}
	(camera, casters)
}

/// Whether the finish's surface look makes see-through panes of the list (`device::surface_of_list`: the bands or the
/// plain look), so that an item of `Extras::cast_with_pane` casts; false when the list has no such item.
pub fn panes_cast(list: &crate::frame::DrawList) -> bool {
	!list.ext.cast_with_pane.is_empty() && crate::device::surface_of_list(list).is_some_and(|s| s.get("plain").is_some() || s.get("bands").is_some())
}

/// Whether `item` casts in three's shadow pass: its own `castShadow`, or, while the surface look makes panes
/// (`panes`, [`panes_cast`]), a primitive whose cast follows its look's transmission (`Extras::cast_with_pane`).
pub fn casts(list: &crate::frame::DrawList, item: &crate::frame::Item, panes: bool) -> bool {
	item.cast_shadow || (panes && item.materials.iter().any(|m| list.ext.cast_with_pane.contains(m)))
}

/// A sprite is not a mesh to three's shadow pass.
pub fn is_sprite(list: &crate::frame::DrawList, item: &crate::frame::Item) -> bool {
	item.materials.iter().any(|m| matches!(list.materials.get(m.0 as usize), Some(crate::frame::Material::Sprite { .. })))
}

/// WebGLShadowMap.render's casting lights of a draw list, in the order `device::light_records` numbers their shadows
/// (the casting lights in list order), each with its shadow camera after the draw's updateMatrices: the stage key (the
/// first casting directional light: the Room's lights come before every record's in a list) fitted to the set by
/// stage-shadow-fit.js, every other one by three's own (shadow_camera). The list's `Shadow` of the key holds what the
/// shadow held before this draw (the box kept when no caster can cast into the view, and the radius and normal bias
/// the fit scales). Lights past the device's limits are the producer's (lights.rs caps).
pub fn casting_lights(list: &crate::frame::DrawList) -> Vec<Casting> {
	use crate::frame::Light;
	let mut out = vec![];
	let mut key_seen = false;
	for (i, l) in list.lights.iter().enumerate() {
		let Some(mut rec) = rec_of(l) else { continue };
		let kind = match l {
			Light::Directional { .. } => 2,
			Light::Point { .. } => 3,
			_ => 4,
		};
		let intensity = list.ext.light_shadows.iter().find(|x| x.light == i).map(|x| x.intensity as f64).unwrap_or(1.0);
		let fitted = kind == 2 && !key_seen;
		key_seen |= kind == 2;
		let mut s = rec.shadow.clone().unwrap();
		let cam = if fitted {
			let (camera, casters) = list_fit_inputs(list);
			let o = s.ortho.unwrap();
			let scale = fitted_width(o[1] - o[0]).map(|w| (w / crate::shadow_fit::SHADOW_MAP_SIZE) / (28.0 / crate::shadow_fit::SHADOW_MAP_SIZE));
			let (user_radius, user_normal_bias) = match scale {
				Some(k) => (s.radius * k, s.normal_bias / 1f64.max(k)),
				None => (s.radius, s.normal_bias),
			};
			let fit = crate::shadow_fit::fit_key_shadow(rec.position, rec.target.unwrap_or([0.0; 3]), &camera, &casters, Some(user_radius), Some(user_normal_bias), [o[0], o[1], o[2], o[3], s.near, s.far], [s.radius, s.normal_bias, s.bias]);
			s.ortho = Some([fit.left, fit.right, fit.top, fit.bottom]);
			s.near = fit.near;
			s.far = fit.far;
			s.radius = fit.radius;
			s.normal_bias = fit.normal_bias;
			s.bias = fit.bias;
			s.map_size = crate::shadow_fit::SHADOW_MAP_SIZE;
			ShadowCam { projection: fit.projection, view: fit.view, matrix: fit.matrix, faces: vec![] }
		} else {
			rec.shadow = Some(s.clone());
			shadow_camera(&rec)
		};
		if kind == 3 {
			s.far = rec.distance.filter(|d| *d != 0.0).unwrap_or(s.far);
		}
		let faces = if kind == 3 {
			let p = rec.position;
			(0..6)
				.map(|f| {
					let t = [p[0] + CUBE_DIRECTIONS[f][0], p[1] + CUBE_DIRECTIONS[f][1], p[2] + CUBE_DIRECTIONS[f][2]];
					(look_at_up(p, t, CUBE_UPS[f]).1, cam.projection)
				})
				.collect()
		} else {
			vec![(cam.view, cam.projection)]
		};
		out.push(Casting { light: i, kind, cam, rec: s, intensity, first_layer: 0, faces, fitted });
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
					// the record's group world matrix (the light sits at its origin)
					let group = node.parent.and_then(|p| dump.nodes.iter().find(|n| n.id == p))?;
					object_light_rec(o, &group.matrix_world, cap.frame as f64, 1.0, fps, aimed)
				}),
				_ => None,
			};
			let Some(rec) = rec else {
				out.push(CaseResult::differs(case, "no light record for this node"));
				continue;
			};
			// a light under a hidden group (a take's visibility) is not in the draw: three draws no map for it and its
			// shadow camera keeps whatever an earlier draw left (page history, not the document): nothing to port, so
			// not counted (port/picture-light.md)
			if !node.shown {
				continue;
			}
			let cam = shadow_camera(&rec);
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
