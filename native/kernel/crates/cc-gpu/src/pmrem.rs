//! The prefiltered environment map (PMREM).
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/extras/PMREMGenerator.js 770 (fromEquirectangular; the mipmapped cube, the GGX and
//!   integration filters)`
//!
//! Measured by: the environment records of the dumps (scene.environment: the target's settings) and three's own PMREM.
//!
//! three r187 makes a cube render target of half floats whose mip levels hold GGX-filtered radiance (level 0 a mirror,
//! the last level roughness 1), not the older cube-UV strip. The port runs the same steps on the CPU: the
//! equirectangular picture into the source cube (four sub-pixel samples), the source's mip chain (2 x 2 averages, as
//! the GPU's mipmap generation), then each PMREM level by the GGX VNDF material (256 Hammersley samples, the source
//! mip matched to each sample's solid angle) or, for the three roughest levels, the integration material (every
//! texel of the 16 x 16 source mip weighted by the GGX lobe). Every target stores half floats, so values are rounded
//! to half after each step as the GPU stores them. The source cube is read as WebGL 2 reads a cube map: bilinear
//! across the faces' edges (seamless filtering), linear between mip levels.
//!
//! Measured against three's own PMREM (tests/picture-surface.rs `pmrem_against_three`, the oracle's
//! `pmrem.jsonl`: stage-sky.jsx's environment map made in a headless Chrome, every level of every face read back).
//!
//! The result is laid out as one picture (`CubeUv`): level `l` (face size `size >> l`) below the levels before it,
//! its six faces in a 3 x 2 grid (+x, -x, +y in the first row, -y, +z, -z in the second), face texel (s, t) the
//! direction of env_light.rs `env_face_uv`.

/// The PMREM three makes from an environment, as one RGBA float picture (see the module head for the layout).
pub struct CubeUv {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<f32>,
	/// face size of level 0 (three's `_cubeSize`)
	pub size: u32,
	/// mip levels (`maxLod + 1`)
	pub levels: u32,
}

impl CubeUv {
	/// The texel (x, y) of `face` at mip `level` (RGBA).
	pub fn texel(&self, level: u32, face: u32, x: u32, y: u32) -> [f32; 4] {
		let ls = self.size >> level;
		let y0: u32 = (0..level).map(|l| 2 * (self.size >> l)).sum();
		let (cx, cy) = ((face % 3) * ls, y0 + (face / 3) * ls);
		let i = (((cy + y) * self.width + cx + x) * 4) as usize;
		[self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
	}
	/// Every texel of every level and face (the atlas's unused corners left out).
	pub fn texels(&self) -> impl Iterator<Item = (u32, u32, u32, u32, [f32; 4])> + '_ {
		(0..self.levels).flat_map(move |l| {
			let ls = self.size >> l;
			(0..6).flat_map(move |f| (0..ls * ls).map(move |i| (l, f, i % ls, i / ls, self.texel(l, f, i % ls, i / ls))))
		})
	}
}

const MIN_SIZE: u32 = 256;
const LOD_MIN: u32 = 3;
const GGX_SAMPLES: u32 = 256;
const INTEGRATION_SIZE: u32 = 16;
const INTEGRATION_LEVELS: u32 = 3;

type V3 = [f32; 3];

fn half(x: f32) -> f32 {
	// rounded to the nearest half float, ties to even, as a GPU store of an RGBA16F target
	if !x.is_finite() || x == 0.0 {
		return x;
	}
	let a = (x as f64).abs();
	if a >= 65520.0 {
		return f32::INFINITY.copysign(x);
	}
	let e = a.log2().floor().max(-14.0);
	let ulp = 2f64.powf(e - 10.0);
	((a / ulp).round_ties_even() * ulp).copysign(x as f64) as f32
}

fn normalize(v: V3) -> V3 {
	let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
	if l > 0.0 { [v[0] / l, v[1] / l, v[2] / l] } else { v }
}

/// The direction of face texel (u, v) in 0..1 (the inverse of env_light.rs `env_face_uv`).
pub fn face_direction(face: usize, u: f32, v: f32) -> V3 {
	let (sc, tc) = (2.0 * u - 1.0, 2.0 * v - 1.0);
	normalize(match face {
		0 => [1.0, -tc, -sc],
		1 => [-1.0, -tc, sc],
		2 => [sc, 1.0, tc],
		3 => [sc, -1.0, -tc],
		4 => [sc, -tc, 1.0],
		_ => [-sc, -tc, -1.0],
	})
}

/// [`face_direction`] for a (u, v) past the face's edge (not normalized; only its axis matters to `face_uv`).
fn face_direction_unclamped(face: usize, u: f32, v: f32) -> V3 {
	let (sc, tc) = (2.0 * u - 1.0, 2.0 * v - 1.0);
	match face {
		0 => [1.0, -tc, -sc],
		1 => [-1.0, -tc, sc],
		2 => [sc, 1.0, tc],
		3 => [sc, -1.0, -tc],
		4 => [sc, -tc, 1.0],
		_ => [-sc, -tc, -1.0],
	}
}

fn face_uv(d: V3) -> (usize, f32, f32) {
	let a = [d[0].abs(), d[1].abs(), d[2].abs()];
	let (face, sc, tc, ma) = if a[0] >= a[1] && a[0] >= a[2] {
		if d[0] > 0.0 { (0, -d[2], -d[1], a[0]) } else { (1, d[2], -d[1], a[0]) }
	} else if a[1] >= a[2] {
		if d[1] > 0.0 { (2, d[0], d[2], a[1]) } else { (3, d[0], -d[2], a[1]) }
	} else if d[2] > 0.0 {
		(4, d[0], -d[1], a[2])
	} else {
		(5, -d[0], -d[1], a[2])
	};
	(face, (sc / ma + 1.0) * 0.5, (tc / ma + 1.0) * 0.5)
}

/// One cube with its mip chain: `levels[l][face]` is (size >> l)^2 RGB texels, row by row.
struct Cube {
	size: u32,
	levels: Vec<[Vec<V3>; 6]>,
}

impl Cube {
	fn new(size: u32, levels: u32) -> Cube {
		Cube { size, levels: (0..levels).map(|l| std::array::from_fn(|_| vec![[0.0; 3]; ((size >> l) * (size >> l)) as usize])).collect() }
	}
	/// Bilinear with seamless cube filtering (WebGL 2 always filters a cube map across its faces): a tap that falls
	/// off the face is read from the face next to it; a tap off a corner, where no fourth texel exists, is the mean
	/// of the three texels around that corner.
	fn bilinear(&self, level: usize, d: V3) -> V3 {
		let s = (self.size >> level) as f32;
		let n = s as i32;
		let (face, u, v) = face_uv(d);
		let px = u * s - 0.5;
		let py = v * s - 0.5;
		let (x0, y0) = (px.floor() as i32, py.floor() as i32);
		let (fx, fy) = (px - x0 as f32, py - y0 as f32);
		let tap = |x: i32, y: i32| -> Option<V3> {
			let (xin, yin) = ((0..n).contains(&x), (0..n).contains(&y));
			if xin && yin {
				return Some(self.levels[level][face][(y * n + x) as usize]);
			}
			if !xin && !yin {
				return None;
			}
			// the tap's centre as a direction, over the edge onto the next face
			let dir = face_direction_unclamped(face, (x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
			let (f2, u2, v2) = face_uv(dir);
			let (x2, y2) = (((u2 * s).floor() as i32).clamp(0, n - 1), ((v2 * s).floor() as i32).clamp(0, n - 1));
			Some(self.levels[level][f2][(y2 * n + x2) as usize])
		};
		let mut t = [tap(x0, y0), tap(x0 + 1, y0), tap(x0, y0 + 1), tap(x0 + 1, y0 + 1)];
		if let Some(miss) = t.iter().position(Option::is_none) {
			let mut m = [0f32; 3];
			for o in t.iter().flatten() {
				for k in 0..3 {
					m[k] += o[k] / 3.0;
				}
			}
			t[miss] = Some(m);
		}
		let t = t.map(Option::unwrap);
		let mut out = [0.0; 3];
		for c in 0..3 {
			let top = t[0][c] * (1.0 - fx) + t[1][c] * fx;
			let bottom = t[2][c] * (1.0 - fx) + t[3][c] * fx;
			out[c] = top * (1.0 - fy) + bottom * fy;
		}
		out
	}
	/// textureLod with LinearMipmapLinear.
	fn sample(&self, d: V3, lod: f32) -> V3 {
		let max = (self.levels.len() - 1) as f32;
		let l = lod.clamp(0.0, max);
		let l0 = l.floor();
		let l1 = (l0 + 1.0).min(max);
		let (a, b) = (self.bilinear(l0 as usize, d), self.bilinear(l1 as usize, d));
		let f = l - l0;
		[a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
	}
	/// generateMipmap: each level the 2 x 2 average of the one above, stored as half floats.
	fn make_mips(&mut self) {
		for l in 1..self.levels.len() {
			let s = (self.size >> l) as usize;
			for face in 0..6 {
				let up = self.levels[l - 1][face].clone();
				let w = s * 2;
				for y in 0..s {
					for x in 0..s {
						let mut c = [0.0; 3];
						for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
							let t = up[(y * 2 + dy) * w + x * 2 + dx];
							for k in 0..3 {
								c[k] += t[k] * 0.25;
							}
						}
						self.levels[l][face][y * s + x] = c.map(half);
					}
				}
			}
		}
	}
}

/// three's `equirectUv` and a bilinear read of the equirectangular picture (clamped to the edge, a DataTexture's
/// default; half floats as stage-sky.jsx uploads them).
fn equirect(width: u32, height: u32, px: &[f32], d: V3) -> V3 {
	let u = d[2].atan2(d[0]) * 0.159_154_94 + 0.5;
	let v = d[1].clamp(-1.0, 1.0).asin() * 0.318_309_9 + 0.5;
	let (w, h) = (width as f32, height as f32);
	let x = (u * w - 0.5).clamp(0.0, w - 1.0);
	let y = (v * h - 0.5).clamp(0.0, h - 1.0);
	let (x0, y0) = (x.floor() as usize, y.floor() as usize);
	let (x1, y1) = ((x0 + 1).min(width as usize - 1), (y0 + 1).min(height as usize - 1));
	let (fx, fy) = (x - x0 as f32, y - y0 as f32);
	let at = |x: usize, y: usize, c: usize| half(px[(y * width as usize + x) * 4 + c]);
	let mut out = [0.0; 3];
	for c in 0..3 {
		let top = at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx;
		let bottom = at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx;
		out[c] = top * (1.0 - fy) + bottom * fy;
	}
	out
}

fn radical_inverse(mut bits: u32) -> f32 {
	bits = bits.rotate_left(16);
	bits = ((bits & 0x5555_5555) << 1) | ((bits & 0xAAAA_AAAA) >> 1);
	bits = ((bits & 0x3333_3333) << 2) | ((bits & 0xCCCC_CCCC) >> 2);
	bits = ((bits & 0x0F0F_0F0F) << 4) | ((bits & 0xF0F0_F0F0) >> 4);
	bits = ((bits & 0x00FF_00FF) << 8) | ((bits & 0xFF00_FF00) >> 8);
	bits as f32 * 2.328_306_4e-10
}

fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// PMREMGGXConvolution for one output direction.
fn ggx(src: &Cube, n: V3, roughness: f32, lod_bias: f32) -> V3 {
	if roughness < 0.001 {
		return src.sample(n, 0.0);
	}
	let alpha = roughness * roughness;
	let alpha2 = alpha * alpha;
	let up = if n[2].abs() < 0.999 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
	let tangent = normalize(cross(up, n));
	let bitangent = cross(n, tangent);
	let (mut color, mut total) = ([0f32; 3], 0f32);
	for i in 0..GGX_SAMPLES {
		let (xi_x, xi_y) = (i as f32 / GGX_SAMPLES as f32, radical_inverse(i));
		let inv_q = 1.0 / (1.0 - xi_x + alpha2 * xi_x);
		let n_dot_l = (1.0 - xi_x - alpha2 * xi_x) * inv_q;
		if n_dot_l > 0.0 {
			let phi = 2.0 * std::f32::consts::PI * xi_y;
			let sin_theta = 2.0 * alpha * (xi_x * (1.0 - xi_x)).sqrt() * inv_q;
			let (c, s) = (phi.cos(), phi.sin());
			let l = [0, 1, 2].map(|k| n[k] * n_dot_l + (tangent[k] * c + bitangent[k] * s) * sin_theta);
			let d = alpha2 * inv_q;
			let lod = (d.log2() + lod_bias).max(0.0);
			let t = src.sample(l, lod);
			for k in 0..3 {
				color[k] += t[k] * n_dot_l;
			}
			total += n_dot_l;
		}
	}
	color.map(|c| c / total)
}

/// PMREMGGXIntegration for one output direction (the source read at `source_lod`, its 16 x 16 level).
fn integrate(src: &Cube, n: V3, roughness: f32, source_lod: f32) -> V3 {
	let alpha = roughness * roughness;
	let alpha2 = alpha * alpha;
	let size = INTEGRATION_SIZE as f32;
	let texel = 2.0 / size;
	let (mut color, mut total) = ([0f32; 3], 0f32);
	for face in 0..3 {
		for y in 0..INTEGRATION_SIZE {
			for x in 0..INTEGRATION_SIZE {
				let uv = [(x as f32 + 0.5) * texel - 1.0, (y as f32 + 0.5) * texel - 1.0];
				let mut dir = match face {
					0 => [1.0, uv[0], uv[1]],
					1 => [uv[0], 1.0, uv[1]],
					_ => [uv[0], uv[1], 1.0],
				};
				let inv_distance = 1.0 / (1.0 + uv[0] * uv[0] + uv[1] * uv[1]).sqrt();
				let mut n_dot_l = n[0] * dir[0] + n[1] * dir[1] + n[2] * dir[2];
				if n_dot_l < 0.0 {
					dir = dir.map(|c| -c);
				}
				n_dot_l = n_dot_l.abs() * inv_distance;
				let d = 1.0 + alpha2 + (alpha2 - 1.0) * n_dot_l;
				let weight = n_dot_l * inv_distance * inv_distance * inv_distance / (d * d);
				let t = src.sample(dir, source_lod);
				for k in 0..3 {
					color[k] += t[k] * weight;
				}
				total += weight;
			}
		}
	}
	color.map(|c| c / total)
}

/// `PMREMGenerator.lodToRoughness(lod, maxLod)`.
pub fn lod_to_roughness(lod: f64, max_lod: f64) -> f64 {
	if max_lod > 0.0 {
		1.0 - (1.0 - lod / max_lod).sqrt()
	} else {
		0.0
	}
}

/// `_setSize(width / 4)` of `fromEquirectangular`: the face size of the PMREM.
pub fn cube_size_for(width: u32) -> u32 {
	let s = width as f64 / 4.0;
	// floorPowerOfTwo: 2 ^ floor(log2(s))
	let p = if s > 0.0 { 2f64.powi(s.log2().floor() as i32) as u32 } else { 0 };
	MIN_SIZE.max(p)
}

/// From an equirectangular RGBA float picture (`fromEquirectangular`).
pub fn from_equirect(width: u32, height: u32, rgba: &[f32]) -> CubeUv {
	let size = cube_size_for(width);
	let source_levels = size.trailing_zeros() + 1;
	let mut src = Cube::new(size, source_levels);
	// PMREMEquirectangularToCubemap: four sub-pixel samples a quarter of the derivative apart
	let s = size as usize;
	for face in 0..6 {
		for y in 0..s {
			for x in 0..s {
				let dir = |x: f32, y: f32| face_direction(face, (x + 0.5) / s as f32, (y + 0.5) / s as f32);
				let d = dir(x as f32, y as f32);
				// a 2 x 2 quad's derivative: the difference across the quad
				let (qx, qy) = ((x & !1) as f32, (y & !1) as f32);
				let a = dir(qx, qy);
				let dx = dir(qx + 1.0, qy).iter().zip(&a).map(|(p, q)| (p - q) * 0.25).collect::<Vec<_>>();
				let dy = dir(qx, qy + 1.0).iter().zip(&a).map(|(p, q)| (p - q) * 0.25).collect::<Vec<_>>();
				let mut c = [0f32; 3];
				for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
					let q = normalize([d[0] + sx * dx[0] + sy * dy[0], d[1] + sx * dx[1] + sy * dy[1], d[2] + sx * dx[2] + sy * dy[2]]);
					let t = equirect(width, height, rgba, q);
					for k in 0..3 {
						c[k] += t[k];
					}
				}
				src.levels[0][face][y * s + x] = c.map(|v| half(v * 0.25));
			}
		}
	}
	src.make_mips();
	let max_lod = size.trailing_zeros() - LOD_MIN;
	let levels = max_lod + 1;
	let source_lod = (size as f32 / INTEGRATION_SIZE as f32).log2();
	let mut out = Cube::new(size, levels);
	for lod in 0..levels {
		let roughness = lod_to_roughness(lod as f64, max_lod as f64) as f32;
		let ls = (size >> lod) as usize;
		let integration = lod > max_lod - INTEGRATION_LEVELS;
		let lod_bias = if roughness > 0.0 { (size as f64).log2() + 0.5 * (6.0 / (GGX_SAMPLES as f64 * (roughness as f64).powi(4))).log2() + 0.5 } else { 0.0 } as f32;
		for face in 0..6 {
			for y in 0..ls {
				for x in 0..ls {
					let n = face_direction(face, (x as f32 + 0.5) / ls as f32, (y as f32 + 0.5) / ls as f32);
					let c = if integration { integrate(&src, n, roughness, source_lod) } else { ggx(&src, n, roughness, lod_bias) };
					out.levels[lod as usize][face][y * ls + x] = c.map(half);
				}
			}
		}
	}
	// the atlas
	let width = 3 * size;
	let height = (0..levels).map(|l| 2 * (size >> l)).sum::<u32>();
	let mut rgba = vec![0f32; (width * height * 4) as usize];
	let mut y0 = 0u32;
	for lod in 0..levels {
		let ls = size >> lod;
		for face in 0..6u32 {
			let (cx, cy) = ((face % 3) * ls, y0 + (face / 3) * ls);
			for y in 0..ls {
				for x in 0..ls {
					let t = out.levels[lod as usize][face as usize][(y * ls + x) as usize];
					let i = (((cy + y) * width + cx + x) * 4) as usize;
					rgba[i..i + 4].copy_from_slice(&[t[0], t[1], t[2], 1.0]);
				}
			}
		}
		y0 += 2 * ls;
	}
	CubeUv { width, height, rgba, size, levels }
}

// ---------------------------------------------------------------------------------------------------------------
// src/stage-environment.js 93: the look's own environment map, the PMREM's input (stage-sky.jsx environmentMap).
// No lane of PORT-PICTURE.md names this file; it is ported here, beside the filter it feeds, as it is.

/// stage-environment.js ENV_WIDTH, ENV_HEIGHT.
pub const ENV_WIDTH: u32 = 128;
pub const ENV_HEIGHT: u32 = 64;
const SUN_SHARE: f64 = 0.8;
const SUN_SPREAD: f64 = 0.085;
const HORIZON_BAND: f64 = 8.0;

fn env_to_linear(c: f64) -> f64 {
	if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
/// `linearRgb(hex)`.
pub fn linear_rgb(hex: &str) -> [f64; 3] {
	let byte = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).map(|b| b as f64).unwrap_or(f64::NAN);
	[1, 3, 5].map(|i| env_to_linear(byte(i) / 255.0))
}
fn luminance(c: [f64; 3]) -> f64 {
	0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}
fn mix3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
	[0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn scale3(a: [f64; 3], k: f64) -> [f64; 3] {
	a.map(|v| v * k)
}
/// `Number(value.toFixed(5))`.
fn round5(a: [f64; 3]) -> [f64; 3] {
	a.map(|v| format!("{v:.5}").parse().unwrap_or(v))
}
fn sky_blend(elevation: f64) -> f64 {
	if elevation <= 0.0 { 0.0 } else { 1.0 - (1.0 - (elevation / 60.0).min(1.0)).powi(2) }
}

/// `environmentSpec`'s answer: what the map is made of (linear RGB).
#[derive(Debug, Clone, PartialEq)]
pub struct EnvSpec {
	pub horizon: [f64; 3],
	pub zenith: [f64; 3],
	pub ground: [f64; 3],
	pub sun_direction: [f64; 3],
	pub sun_color: [f64; 3],
}

/// `environmentSpec(lighting, keyLight, sky)`: `lighting` and `keyLight` normalized (stage-lighting.js), `sky` the
/// horizon colour the look resolved; None when envLight is 0.
pub fn environment_spec(lighting: &cc_doc::json::Value, key: &cc_doc::json::Value, sky: &str) -> Option<EnvSpec> {
	use cc_doc::json::Value;
	let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	let st = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(String::from);
	if !(n(lighting, "envLight") > 0.0) {
		return None;
	}
	let horizon = linear_rgb(sky);
	let zenith = linear_rgb(&st(lighting, "skyTop").unwrap_or_else(|| sky.to_string()));
	let sky_light = linear_rgb(&st(lighting, "hemiSky").unwrap_or_default());
	let (mut weighted, mut weights) = (0.0, 0.0);
	for step in 0..90 {
		let elevation = step as f64 + 0.5;
		let cos = (elevation * std::f64::consts::PI / 180.0).cos();
		weighted += luminance(mix3(horizon, zenith, sky_blend(elevation))) * cos;
		weights += cos;
	}
	let mean = weighted / weights;
	let target = luminance(sky_light);
	let (low, high) = if mean > 1e-6 { (scale3(horizon, target / mean), scale3(zenith, target / mean)) } else { (sky_light, sky_light) };
	let (kx, ky, kz) = (n(key, "x"), n(key, "y"), n(key, "z"));
	let h = (kx * kx + ky * ky + kz * kz).sqrt();
	let length = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
	let key_color = linear_rgb(&st(key, "color").unwrap_or_else(|| "#ffffff".into()));
	let l = luminance(key_color);
	let key_luma = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
	let share = SUN_SHARE * (1.0 - 0.6 * n(lighting, "shadowSoftness"));
	Some(EnvSpec {
		horizon: round5(low),
		zenith: round5(high),
		ground: round5(linear_rgb(&st(lighting, "hemiGround").unwrap_or_default())),
		sun_direction: round5([kx / length, ky / length, kz / length]),
		sun_color: round5(scale3(key_color, (share * target) / (2.0 * SUN_SPREAD) / key_luma)),
	})
}

/// `environmentRadiance(spec, [x, y, z])`.
pub fn environment_radiance(spec: &EnvSpec, d: [f64; 3]) -> [f64; 3] {
	let elevation = d[1].clamp(-1.0, 1.0).asin() * 180.0 / std::f64::consts::PI;
	let sky_at = mix3(spec.horizon, spec.zenith, sky_blend(elevation));
	let base = if elevation >= 0.0 { sky_at } else { mix3(spec.horizon, spec.ground, (-elevation / HORIZON_BAND).min(1.0)) };
	let s = spec.sun_direction;
	let cos = d[0] * s[0] + d[1] * s[1] + d[2] * s[2];
	let glow = ((cos - 1.0) / SUN_SPREAD).exp();
	[0, 1, 2].map(|i| base[i] + spec.sun_color[i] * glow)
}

/// `environmentPixels(spec, width, height)`: RGBA floats (Float32Array), rows from straight down to straight up.
pub fn environment_pixels(spec: &EnvSpec, width: u32, height: u32) -> Vec<f32> {
	let mut data = vec![0f32; (width * height * 4) as usize];
	for row in 0..height {
		let elevation = ((row as f64 + 0.5) / height as f64 - 0.5) * std::f64::consts::PI;
		let (cos_el, y) = (elevation.cos(), elevation.sin());
		for column in 0..width {
			let azimuth = ((column as f64 + 0.5) / width as f64 - 0.5) * 2.0 * std::f64::consts::PI;
			let r = environment_radiance(spec, [azimuth.cos() * cos_el, y, azimuth.sin() * cos_el]);
			let i = ((row * width + column) * 4) as usize;
			data[i..i + 4].copy_from_slice(&[r[0] as f32, r[1] as f32, r[2] as f32, 1.0]);
		}
	}
	data
}

/// The stage's environment as the scene pass takes it (lane bind-surface): stage-sky.jsx `StageAtmosphere`'s
/// `scene.environment` source before the PMREM, `scene.environmentIntensity` and `scene.environmentRotation`.
#[derive(Debug, Clone)]
pub struct StageEnvironment {
	/// The equirectangular source (`frame::FloatTexture`: linear RGBA, rows top first).
	pub source: crate::frame::FloatTexture,
	pub intensity: f32,
	/// Euler XYZ, radians (stage-sky.jsx: `(0, hdrRotation, 0)`).
	pub rotation: [f32; 3],
}

/// `StageAtmosphere({ lighting, keyLight, theme, grid })`'s environment for a stage (`scene.stage`: `lighting`,
/// `keyLight`): a built-in HDR map (stage-hdr-map.js, drawn here) is the light when the look names one; a map of
/// the project's files is not here, so, as the page does until a file loads, the look's own sky lights
/// (stage-environment.js). None when the look has no environment (envLight 0 and no HDR map). What a producer of
/// draw lists (the viewport's and the picture's list, the oracle's) puts into `Extras::environment_source`,
/// `Look::environment_intensity` and `Extras::environment_rotation`.
pub fn stage_environment(stage: &cc_doc::json::Value, light_theme: bool, grid: bool) -> Option<StageEnvironment> {
	use cc_doc::json::Value;
	let look = crate::lights::stage_look(stage.get("lighting"), stage.get("keyLight"), light_theme, grid);
	let num = |v: Option<&Value>| v.and_then(Value::as_f64);
	if let Some(hdr) = look.get("hdr").filter(|h| !h.is_null()) {
		if let Some(id) = hdr.get("id").and_then(Value::as_str).filter(|id| crate::hdr::is_builtin_hdr_id(id)) {
			if let Ok((map, _, _)) = crate::hdr::builtin_map(id) {
				// the map's rows run up from straight down (a DataTexture); FloatTexture holds them top first
				let (w, h) = (map.width as usize, map.height as usize);
				let mut rgba = vec![0f32; w * h * 4];
				for y in 0..h {
					for i in 0..w * 4 {
						let v = map.data[y * w * 4 + i];
						rgba[(h - 1 - y) * w * 4 + i] = if map.half { crate::hdr::from_half(v) as f32 } else { v as f32 };
					}
				}
				let turn = num(hdr.get("rotation")).unwrap_or(0.0) * std::f64::consts::PI / 180.0;
				return Some(StageEnvironment {
					source: crate::frame::FloatTexture { width: map.width, height: map.height, rgba },
					intensity: num(hdr.get("envIntensity")).unwrap_or(0.0) as f32,
					rotation: [0.0, turn as f32, 0.0],
				});
			}
		}
	}
	let spec = look.get("env").filter(|e| !e.is_null())?;
	let v3 = |v: Option<&Value>| -> [f64; 3] {
		let a = v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect::<Vec<_>>()).unwrap_or_default();
		[0, 1, 2].map(|i| a.get(i).copied().unwrap_or(f64::NAN))
	};
	let spec = EnvSpec {
		horizon: v3(spec.get("horizon")),
		zenith: v3(spec.get("zenith")),
		ground: v3(spec.get("ground")),
		sun_direction: v3(spec.path(&["sun", "direction"])),
		sun_color: v3(spec.path(&["sun", "color"])),
	};
	let px = environment_pixels(&spec, ENV_WIDTH, ENV_HEIGHT);
	let row = (ENV_WIDTH * 4) as usize;
	let mut rgba = vec![0f32; px.len()];
	for y in 0..ENV_HEIGHT as usize {
		let to = ENV_HEIGHT as usize - 1 - y;
		rgba[to * row..to * row + row].copy_from_slice(&px[y * row..y * row + row]);
	}
	// stage-sky.jsx: hdrLight and hdrTurn are null and 0 until a map has loaded: the look's own intensity, no turn
	Some(StageEnvironment { source: crate::frame::FloatTexture { width: ENV_WIDTH, height: ENV_HEIGHT, rgba }, intensity: num(look.get("envIntensity")).unwrap_or(0.0) as f32, rotation: [0.0; 3] })
}

/// The equirectangular source of `FloatTexture` (rows top first) in the order `from_equirect` reads (rows up from
/// straight down, as three's DataTexture holds them).
pub fn equirect_rows_up(t: &crate::frame::FloatTexture) -> Vec<f32> {
	let row = (t.width * 4) as usize;
	let h = t.height as usize;
	let mut out = vec![0f32; row * h];
	for y in 0..h {
		let from = h - 1 - y;
		if let Some(src) = t.rgba.get(from * row..from * row + row) {
			out[y * row..y * row + row].copy_from_slice(src);
		}
	}
	out
}

/// The module against the JS original's records (tests/traces.rs runs it). The dumps keep scene.environment as a
/// record without texels (three's render target texture), so what can be compared is the texture three made: every
/// environment record against the PMREM target's settings (a cube of half floats, linear colour, mip-mapped linear
/// filtering, no mipmap generation, a render target texture). The values themselves have no JS reference in the
/// corpus (they are measured against three's own PMREM by tests/picture-surface.rs `pmrem_against_three`); one
/// property of the filter is checked on the port alone and named as such (a constant map stays constant at every
/// level).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	use cc_doc::json::Value;
	let mut out = vec![];
	for (doc, name) in inputs.captures() {
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Some(dump) = cap.dump.as_ref() else { continue };
		let Some(env) = dump.scene.get("environment").filter(|e| !e.is_null()) else { continue };
		let case = format!("{doc}/{name} scene.environment");
		let want: [(&str, Value); 8] = [
			("class", Value::str("CubeTexture")),
			("mapping", Value::num(301.0)),
			("type", Value::num(1016.0)),
			("colorSpace", Value::str("srgb-linear")),
			("minFilter", Value::num(1008.0)),
			("magFilter", Value::num(1006.0)),
			("generateMipmaps", Value::Bool(false)),
			("isRenderTargetTexture", Value::Bool(true)),
		];
		let bad = want.iter().find(|(k, v)| env.get(k) != Some(v));
		out.push(match bad {
			None => CaseResult::same(case),
			Some((k, v)) => CaseResult::differs(case, format!("{k}: js {}, PMREM target {}", env.get(k).map(|x| x.to_json()).unwrap_or("absent".into()), v.to_json())),
		});
	}
	// the port alone: a constant map
	let (w, h) = (128u32, 64u32);
	let c = [0.25f32, 0.5, 1.5];
	let px: Vec<f32> = (0..w * h).flat_map(|_| [c[0], c[1], c[2], 1.0]).collect();
	let p = from_equirect(w, h, &px);
	let worst = p.texels().map(|(_, _, _, _, t)| (0..3).map(|k| ((t[k] - c[k]) / c[k]).abs()).fold(0f32, f32::max)).fold(0f32, f32::max);
	let expect = format!("port alone: a constant map stays constant (size {}, {} levels, largest relative error {worst:e})", p.size, p.levels);
	out.push(if worst < 2e-3 { CaseResult::same(expect) } else { CaseResult::differs(expect, "the filter changes a constant map") });
	out
}
