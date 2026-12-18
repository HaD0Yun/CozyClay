//! The data passes: depth and normal (render-passes.js, depth-plate.js).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/render-passes.js 204` (the ramp, the pass materials, what is hidden and veiled for a pass)
//! - `src/depth-plate.js 205` (the depth plate made from the half-float read-back: tone by the shot's surfaces, relief,
//!   the soft edges)
//!
//! Measured by: module cases render-passes.jsonl; pictures pass-depth-*.png, pass-normal-*.png.
//!
//! The draw of a pass is `device::GpuRenderer::render` with `Output::Depth` (the depth still of the page, `depthStill`
//! with a renderer that reads half floats back: the ramp "ratio" drawn into a half-float target, then the plate made
//! here) or `Output::Normal` (three's `MeshNormalMaterial` over every surface, drawn into the sRGB target). The numbers
//! of the plate are kept in the JS's own storage types (Float32Array as f32, Uint8ClampedArray rounding) so a plate
//! made from the same half floats is the same bytes.
use crate::cases::{Inputs, ModuleCase};
use crate::measure::{same_num, CaseResult};
use cc_doc::json::Value;

/// `DEPTH_RANGE_M`: how far the grey ramp reaches, in metres.
pub const DEPTH_RANGE_M: f64 = 40.0;
/// `PASS_KINDS`.
pub const PASS_KINDS: [&str; 2] = ["depth", "normal"];

/// `CURVES`: the ramp's curve by name, as the shader's `uCurve`.
pub fn curve_number(curve: &str) -> f64 {
	match curve {
		"linear" => 0.0,
		"inverse" => 1.0,
		"log" => 2.0,
		"ratio" => 3.0,
		// `CURVES[depthCurve] ?? 0`
		_ => 0.0,
	}
}

/// three's `SRGBToLinear` (ColorManagement.js).
pub fn srgb_to_linear(c: f64) -> f64 {
	if c < 0.04045 {
		c * 0.0773993808
	} else {
		(c * 0.9478672986 + 0.0521327014).powf(2.4)
	}
}

/// `greyDistance`: the distance a pre-pass byte stands for, drawn with `curve` over near..far.
pub fn grey_distance(grey: f64, near: f64, far: f64, curve: &str) -> f64 {
	let encoded = 0f64.max(255f64.min(grey)) / 255.0;
	if curve == "log" {
		return near * (far / near).powf(1.0 - encoded);
	}
	let linear = srgb_to_linear(encoded);
	if curve == "inverse" {
		return 1.0 / (linear * (1.0 / near - 1.0 / far) + 1.0 / far);
	}
	near + (far - near) * (1.0 - linear)
}

/// three's `LinearToSRGB` (ColorManagement.js): the encoding of a colour uniform or clear colour into an sRGB output.
pub fn linear_to_srgb_js(c: f64) -> f64 {
	if c < 0.0031308 {
		c * 12.92
	} else {
		1.055 * c.powf(0.41666) - 0.055
	}
}

fn clamp01(x: f64) -> f64 {
	// Math.max(0, Math.min(1, x)): NaN stays NaN
	if x.is_nan() {
		return x;
	}
	0f64.max(1f64.min(x))
}

/// `depthGrey`: the grey (0 far .. 1 near) the pass draws for distance `d` over near..far.
pub fn depth_grey(d: f64, near: f64, far: f64, curve: &str) -> f64 {
	if curve == "log" {
		return 1.0 - clamp01((d.max(near) / near).ln() / (far / near).ln());
	}
	if curve == "inverse" {
		return clamp01((1.0 / d.max(near) - 1.0 / far) / (1.0 / near - 1.0 / far));
	}
	1.0 - clamp01((d - near) / (far - near).max(0.0001))
}

/// `passFileName`.
pub fn pass_file_name(kind: &str) -> Result<String, String> {
	if !PASS_KINDS.contains(&kind) {
		return Err(format!("Unknown render pass: {kind}"));
	}
	Ok(format!("blocking-frame-{kind}.png"))
}

/// `DEPTH_RAMP` and the depth pass's fragment (`DEPTH_FRAGMENT`) in WGSL: `depth_ramp(d, near, far, curve)`.
pub const DEPTH_RAMP_WGSL: &str = r#"
fn depth_ramp(d: f32, near: f32, far: f32, curve: f32) -> f32 {
	if (curve > 1.5) {
		let grey = 1.0 - clamp(log(max(d, near) / near) / log(far / near), 0.0, 1.0);
		if (curve > 2.5) { return grey; }
		if (grey <= 0.04045) { return grey / 12.92; }
		return pow((grey + 0.055) / 1.055, 2.4);
	}
	if (curve > 0.5) { return clamp((1.0 / max(d, near) - 1.0 / far) / (1.0 / near - 1.0 / far), 0.0, 1.0); }
	return 1.0 - clamp((d - near) / max(far - near, 0.0001), 0.0, 1.0);
}
"#;

/// The uniforms of the depth pass material (`passMaterial("depth", ...)`): uNear, uRange, uCurve, uCover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthRamp {
	pub near: f32,
	pub range: f32,
	pub curve: f32,
	pub cover: f32,
}

/// `passMaterial("depth", camera, depthRange, depthCurve)`'s uniforms.
pub fn depth_ramp(camera_near: Option<f64>, depth_range: Option<(f64, f64)>, depth_curve: &str) -> DepthRamp {
	let near = match depth_range {
		Some((n, _)) if n.is_finite() => n,
		_ => match camera_near {
			Some(n) if n.is_finite() => n,
			_ => 0.1,
		},
	};
	let range = match depth_range {
		Some((_, f)) if f.is_finite() => f,
		_ => DEPTH_RANGE_M,
	};
	DepthRamp { near: near as f32, range: range as f32, curve: curve_number(depth_curve) as f32, cover: 1.0 }
}

/// `GLASS_PANE_OPACITY` (material-presets.js).
pub const GLASS_PANE_OPACITY: f64 = 0.22;

/// `surfaceCover` of one material: 1 for a solid, the (authored) opacity of a see-through one, the plain pane's share
/// for clear glass (`transmission`).
pub fn material_cover(transparent: bool, authored_opacity: f64, transmission: f64) -> f64 {
	if transparent && authored_opacity < 1.0 {
		authored_opacity
	} else if transmission > 0.0 {
		1.0 - transmission * (1.0 - GLASS_PANE_OPACITY)
	} else {
		1.0
	}
}

/// The veil's cover as `renderPass` keys it: `Math.round(surfaceCover(node) * 100) / 100`.
pub fn veil_cover(cover: f64) -> f64 {
	js_round(cover * 100.0) / 100.0
}

/// `Math.round`: the nearest integer, halves toward +infinity.
pub fn js_round(x: f64) -> f64 {
	if !x.is_finite() {
		return x;
	}
	let f = x.floor();
	if x - f >= 0.5 {
		f + 1.0
	} else {
		f
	}
}

/// A store into a `Uint8ClampedArray` (ToUint8Clamp: NaN 0, clamped, halves to even).
pub fn u8_clamped(x: f64) -> u8 {
	if x.is_nan() || x <= 0.0 {
		return 0;
	}
	if x >= 255.0 {
		return 255;
	}
	let f = x.floor();
	let r = if f + 0.5 < x {
		f + 1.0
	} else if x < f + 0.5 {
		f
	} else if (f as u32) % 2 == 0 {
		f
	} else {
		f + 1.0
	};
	r as u8
}

// ---------------------------------------------------------------------------------------------------------------
// depth-plate.js

/// `DEPTH_SOFTEN_PX`.
pub const DEPTH_SOFTEN_PX: f64 = 0.6;
const BINS: usize = 1024;
const CLIP: f64 = 0.01;
const TONE_BY_SURFACE: f64 = 0.5;
const RELIEF: f64 = 3.0;
const RELIEF_REACH: f64 = 0.02;
const RELIEF_SPAN: f64 = 0.045;
const STEP: usize = 4;

/// `halfFloats()`: every half float as a number by its 16 bits (exponent 31 reads 0), as a Float32Array.
pub fn half_floats() -> Vec<f32> {
	(0..65536u32)
		.map(|bits| {
			let exponent = (bits >> 10) & 31;
			let mantissa = (bits & 1023) as f64;
			let sign = if bits & 32768 != 0 { -1.0 } else { 1.0 };
			(if exponent == 0 {
				sign * 2f64.powi(-14) * (mantissa / 1024.0)
			} else if exponent == 31 {
				0.0
			} else {
				sign * 2f64.powi(exponent as i32 - 15) * (1.0 + mantissa / 1024.0)
			}) as f32
		})
		.collect()
}

/// `countDepthGreys`: one pre-pass frame's greys into 256 bins, every 16th pixel.
pub fn count_depth_greys(depth: &[u8], counts: &mut [u32; 256]) {
	let mut i = 0;
	while i < depth.len() {
		counts[depth[i] as usize] += 1;
		i += 64;
	}
}

/// `depthRangeFromCounts`.
pub fn depth_range_from_counts(counts: &[u32; 256], near: f64, far: f64, curve: &str) -> (f64, f64) {
	let mut total = 0f64;
	for g in 1..256 {
		total += counts[g] as f64;
	}
	if total == 0.0 {
		return (near, far);
	}
	let (mut low, mut high) = (1usize, 255usize);
	let mut seen = counts[low] as f64;
	while seen < total * CLIP && low < 255 {
		low += 1;
		seen += counts[low] as f64;
	}
	let mut seen = counts[high] as f64;
	while seen < total * CLIP && high > 1 {
		high -= 1;
		seen += counts[high] as f64;
	}
	let nearest = near.max(grey_distance(high as f64 + 0.5, near, far, curve));
	let farthest = grey_distance(low as f64 - 0.5, near, far, curve).max(nearest * 1.01);
	let give = (farthest / nearest).powf(0.05);
	(near.max(nearest / give), farthest * give)
}

/// `createDepthSoftener(width, height, sigma)`: the red channel under a gaussian, grey RGBA out (alpha 255).
pub struct DepthSoftener {
	width: usize,
	height: usize,
	radius: i64,
	kernel: Vec<f32>,
	sum: f64,
}

impl DepthSoftener {
	pub fn new(width: u32, height: u32, sigma: f64) -> DepthSoftener {
		let radius = 1i64.max((sigma * 3.0).ceil() as i64);
		let kernel: Vec<f32> = (0..(radius * 2 + 1)).map(|i| (-(((i - radius) * (i - radius)) as f64) / (2.0 * sigma * sigma)).exp() as f32).collect();
		let sum = kernel.iter().fold(0f64, |t, &w| t + w as f64);
		DepthSoftener { width: width as usize, height: height as usize, radius, kernel, sum }
	}

	fn pass(&self, from: &[f32], to: &mut [f32], n: usize, step: usize, lines: usize, line_step: usize) {
		let r = self.radius;
		for line in 0..lines {
			let base = line * line_step;
			for i in 0..n {
				let mut acc = 0f64;
				for k in -r..=r {
					let j = (n as i64 - 1).min(0i64.max(i as i64 + k)) as usize;
					acc += self.kernel[(k + r) as usize] as f64 * from[base + j * step] as f64;
				}
				to[base + i * step] = (acc / self.sum) as f32;
			}
		}
	}

	/// `soften(frame, rgba)`.
	pub fn soften(&self, rgba: &[u8]) -> Vec<u8> {
		let count = self.width * self.height;
		let mut a: Vec<f32> = (0..count).map(|i| rgba[i * 4] as f32).collect();
		let mut b = vec![0f32; count];
		self.pass(&a, &mut b, self.width, 1, self.height, self.width);
		self.pass(&b, &mut a, self.height, self.width, self.width, 1);
		let mut out = vec![0u8; count * 4];
		for i in 0..count {
			let v = u8_clamped(a[i] as f64);
			out[i * 4] = v;
			out[i * 4 + 1] = v;
			out[i * 4 + 2] = v;
			out[i * 4 + 3] = 255;
		}
		out
	}
}

/// `createDepthPlate(width, height)`: the plate maker of one shot.
pub struct DepthPlate {
	width: usize,
	height: usize,
	table: Vec<f32>,
	counts: Vec<f64>,
	tone: Vec<f32>,
	lw: usize,
	lh: usize,
	low: Vec<f32>,
	across: Vec<f32>,
	level: Vec<f32>,
	inside: Vec<u8>,
	near: Vec<f32>,
	soften: DepthSoftener,
	radius: usize,
	beside: Vec<f32>,
	same: Vec<f32>,
	span: f64,
}

impl DepthPlate {
	pub fn new(width: u32, height: u32) -> DepthPlate {
		let (w, h) = (width as usize, height as usize);
		let (lw, lh) = (w.div_ceil(STEP), h.div_ceil(STEP));
		let radius = 2i64.max(js_round((RELIEF_SPAN * h as f64) / STEP as f64 / 2.0) as i64) as usize;
		let beside = (0..=radius).map(|k| (-((k * k) as f64) / (2.0 * (radius as f64 / 2.0).powi(2))).exp() as f32).collect();
		let same = (0..257).map(|i| if i == 256 { 0.0 } else { (-((i as f64 / 64.0).powi(2)) / 2.0).exp() as f32 }).collect();
		DepthPlate {
			width: w,
			height: h,
			table: half_floats(),
			counts: vec![0.0; BINS],
			tone: (0..=BINS).map(|i| (i as f64 / BINS as f64) as f32).collect(),
			lw,
			lh,
			low: vec![0.0; lw * lh],
			across: vec![0.0; lw * lh],
			level: vec![0.0; lw * lh],
			inside: vec![0; lw * lh],
			near: vec![0.0; w * h],
			soften: DepthSoftener::new(width, height, (DEPTH_SOFTEN_PX * h as f64) / 1080.0),
			radius,
			beside,
			same,
			span: 1.0,
		}
	}

	fn alike(&self, a: f32, b: f32) -> f32 {
		let i = js_round(((a as f64 - b as f64).abs() / RELIEF_REACH) * 64.0);
		self.same[256f64.min(i) as usize]
	}

	fn levels(&mut self) {
		let (w, h, lw, lh) = (self.width, self.height, self.lw, self.lh);
		let near = &self.near;
		for y in 0..lh {
			for x in 0..lw {
				let at = (h - 2).min(y * STEP + 2) * w + (w - 2).min(x * STEP + 2);
				let t = near[at] as f64;
				self.low[y * lw + x] = near[at];
				let d = |j: usize| (near[j] as f64 - t).abs() < RELIEF_REACH;
				self.inside[y * lw + x] = (d(at + 1) && d(at + w) && d(at.saturating_sub(1)) && d(at.saturating_sub(w))) as u8;
			}
		}
		// [[low, across, lw, 1, lh, lw], [across, level, lh, lw, lw, 1]]
		for pass in 0..2 {
			let (n, step, lines, line_step) = if pass == 0 { (lw, 1, lh, lw) } else { (lh, lw, lw, 1) };
			let from = if pass == 0 { self.low.clone() } else { self.across.clone() };
			let mut to = vec![0f32; lw * lh];
			for line in 0..lines {
				for i in 0..n {
					let at = line * line_step + i * step;
					let centre = self.low[at];
					let reach = self.radius.min(i).min(n - 1 - i);
					let (mut acc, mut weights) = (from[at] as f64, 1f64);
					for k in 1..=reach {
						let (a, b) = (at - k * step, at + k * step);
						let wa = self.inside[a] as f64 * self.alike(self.low[a], centre) as f64;
						let wb = self.inside[b] as f64 * self.alike(self.low[b], centre) as f64;
						let weight = self.beside[k] as f64 * wa.min(wb);
						acc += weight * (from[a] as f64 + from[b] as f64);
						weights += 2.0 * weight;
					}
					to[at] = (acc / weights) as f32;
				}
			}
			if pass == 0 {
				self.across = to;
			} else {
				self.level = to;
			}
		}
		for i in 0..self.level.len() {
			self.level[i] = (self.low[i] as f64 - self.level[i] as f64) as f32;
		}
	}

	/// `survey(half)`: count a pre-pass frame (RGBA half floats).
	pub fn survey(&mut self, half: &[u16]) {
		let mut i = 0;
		while i < half.len() {
			let t = self.table[half[i] as usize];
			if t > 0.0 {
				self.counts[(BINS - 1).min((t as f64 * BINS as f64).floor() as usize)] += 1.0;
			}
			i += 64;
		}
	}

	/// `settle()`: the shot's tone curve from the counts.
	pub fn settle(&mut self) {
		let total: f64 = self.counts.iter().sum();
		if total == 0.0 {
			return;
		}
		let (mut first, mut last) = (0usize, BINS - 1);
		let mut seen = self.counts[first];
		while seen < total * CLIP && first < BINS - 1 {
			first += 1;
			seen += self.counts[first];
		}
		let mut seen = self.counts[last];
		while seen < total * CLIP && last > 0 {
			last -= 1;
			seen += self.counts[last];
		}
		let give = (last as f64 + 1.0 - first as f64) * 0.05;
		let from = 0f64.max(first as f64 - give);
		let to = (BINS as f64).min(last as f64 + 1.0 + give);
		self.span = (to - from) / BINS as f64;
		let mut seen = 0f64;
		for i in 0..=BINS {
			self.tone[i] = ((1.0 - TONE_BY_SURFACE) * 1f64.min(0f64.max((i as f64 - from) / (to - from))) + TONE_BY_SURFACE * (seen / total)) as f32;
			seen += self.counts.get(i).copied().unwrap_or(0.0);
		}
	}

	/// `bytes(half)`: a frame's plate as RGBA bytes in the read-back's row order.
	pub fn bytes(&mut self, half: &[u16]) -> Vec<u8> {
		let (w, h, lw, lh) = (self.width, self.height, self.lw, self.lh);
		for i in 0..w * h {
			self.near[i] = self.table[half[i * 4] as usize];
		}
		self.levels();
		let mut grey = vec![0u8; w * h * 4];
		let near = &self.near;
		for y in 0..h {
			let fy = (lh as f64 - 1.0).min(0f64.max((y as f64 - 2.0) / STEP as f64));
			let y0 = ((lh - 2) as f64).min(fy.floor());
			let ty = fy - y0;
			let y0 = y0 as usize;
			for x in 0..w {
				let at = y * w + x;
				let t = near[at];
				let mut value = 0f64;
				if t > 0.0 {
					let fx = (lw as f64 - 1.0).min(0f64.max((x as f64 - 2.0) / STEP as f64));
					let x0 = ((lw - 2) as f64).min(fx.floor());
					let tx = fx - x0;
					let corner = y0 * lw + x0 as usize;
					let ins = |c: usize| self.inside[c] as f64;
					let w00 = ins(corner) * (1.0 - tx) * (1.0 - ty) * self.alike(self.low[corner], t) as f64;
					let w10 = ins(corner + 1) * tx * (1.0 - ty) * self.alike(self.low[corner + 1], t) as f64;
					let w01 = ins(corner + lw) * (1.0 - tx) * ty * self.alike(self.low[corner + lw], t) as f64;
					let w11 = ins(corner + lw + 1) * tx * ty * self.alike(self.low[corner + lw + 1], t) as f64;
					let weights = w00 + w10 + w01 + w11;
					let lv = |c: usize| self.level[c] as f64;
					let relief = if weights > 1e-4 { (w00 * lv(corner) + w10 * lv(corner + 1) + w01 * lv(corner + lw) + w11 * lv(corner + lw + 1)) / weights } else { 0.0 };
					let bin = (BINS as f64 - 1e-3).min(t as f64 * BINS as f64);
					let edge = bin.floor() as usize;
					let curve = self.tone[edge] as f64 + (self.tone[edge + 1] as f64 - self.tone[edge] as f64) * (bin - edge as f64);
					let within = |other: usize| (near[other] as f64 - t as f64).abs() < RELIEF_REACH;
					let whole = within(if x > 0 { at - 1 } else { at }) && within(if x < w - 1 { at + 1 } else { at }) && within(if y > 0 { at - w } else { at }) && within(if y < h - 1 { at + w } else { at });
					value = curve + if whole { (RELIEF * relief) / self.span } else { 0.0 };
				}
				grey[at * 4] = u8_clamped(value * 255.0);
			}
		}
		self.soften.soften(&grey)
	}
}

/// `depthStill` for a renderer that reads half floats back: the plate of one frame made from its own surfaces.
/// `half` is the PLATE_PASS read-back (RGBA half floats, rows in GL order: bottom up); the answer is RGBA bytes in the
/// same row order.
pub fn depth_still(width: u32, height: u32, half: &[u16]) -> Vec<u8> {
	let mut plate = DepthPlate::new(width, height);
	plate.survey(half);
	plate.settle();
	plate.bytes(half)
}

/// `SURVEYED`: about how many frames of a shot the plate's pre-pass reads.
pub const SURVEYED: u32 = 120;

/// `surveyedDepthPlate`: a shot's plate maker with its tone curve made from a pre-pass over about [`SURVEYED`] frames,
/// evenly spread, the last one always. `draw(frame)` answers that frame's PLATE_PASS read-back (RGBA half floats, GL
/// row order).
pub fn surveyed_depth_plate(width: u32, height: u32, start: u32, end: u32, mut draw: impl FnMut(u32) -> Vec<u16>) -> DepthPlate {
	let mut plate = DepthPlate::new(width, height);
	let stride = 1u32.max((end - start + 1).div_ceil(SURVEYED));
	let mut frame = start;
	while frame <= end {
		plate.survey(&draw(frame));
		frame = if frame < end { end.min(frame + stride) } else { frame + 1 };
	}
	plate.settle();
	plate
}

/// `depthRangeOverFrames`: the range of a depth video drawn with one curve straight into 8 bits, from one pre-pass
/// over its frames; `draw(frame)` answers the frame's pre-pass bytes from `near` to the stage's working depth.
pub fn depth_range_over_frames(start: u32, end: u32, near: f64, curve: &str, mut draw: impl FnMut(u32) -> Vec<u8>) -> (f64, f64) {
	let mut counts = [0u32; 256];
	for frame in start..=end {
		count_depth_greys(&draw(frame), &mut counts);
	}
	depth_range_from_counts(&counts, near, DEPTH_RANGE_M, curve)
}

// ---------------------------------------------------------------------------------------------------------------
// The module check

/// A module-case argument as a number (`{ "number": "NaN" }` for the values JSON has no word for).
pub fn arg_num(v: &Value) -> f64 {
	if let Some(x) = v.as_f64() {
		return x;
	}
	match v.get("number").and_then(Value::as_str) {
		Some("NaN") => f64::NAN,
		Some("Infinity") => f64::INFINITY,
		Some("-Infinity") => f64::NEG_INFINITY,
		_ => f64::NAN,
	}
}

fn arg(c: &ModuleCase, i: usize) -> Option<&Value> {
	c.args.as_arr().and_then(|a| a.get(i))
}

fn one(c: &ModuleCase) -> Option<String> {
	let n = |i: usize| arg(c, i).map(arg_num).unwrap_or(f64::NAN);
	let s = |i: usize| arg(c, i).and_then(Value::as_str).unwrap_or("linear").to_string();
	let got: Result<Value, String> = match c.fn_name.as_str() {
		"depthGrey" => Ok(Value::Num(depth_grey(n(0), n(1), n(2), &s(3)))),
		"greyDistance" => Ok(Value::Num(grey_distance(n(0), n(1), n(2), &s(3)))),
		"passFileName" => pass_file_name(arg(c, 0).and_then(Value::as_str).unwrap_or("")).map(Value::Str),
		f => return Some(format!("no port of {f}")),
	};
	compare(&got, c)
}

/// A port's answer against the JS's: the value (numbers by `same_num`), or the same refusal words.
pub fn compare(got: &Result<Value, String>, c: &ModuleCase) -> Option<String> {
	match (got, &c.out, &c.threw) {
		(Err(e), _, Some(t)) => (e != t).then(|| format!("refused '{e}' vs '{t}'")),
		(Err(e), _, None) => Some(format!("refused '{e}', the JS answered")),
		(Ok(v), _, Some(t)) => Some(format!("answered {}, the JS refused '{t}'", v.to_json())),
		(Ok(v), Some(o), None) => same_value(v, o).then_some(()).map_or_else(|| Some(format!("{} vs {}", v.to_json(), o.to_json())), |_| None),
		(Ok(_), None, None) => Some("no JS answer".into()),
	}
}

/// Values the same by the pass line: numbers by `same_num`, the rest exactly, objects by the same keys.
pub fn same_value(a: &Value, b: &Value) -> bool {
	match (a, b) {
		(Value::Num(x), Value::Num(y)) => same_num(*x, *y),
		(Value::Arr(x), Value::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_value(p, q)),
		(Value::Obj(_), Value::Obj(_)) => {
			let (Some(x), Some(y)) = (a.as_obj(), b.as_obj()) else { return false };
			let mut kx: Vec<&String> = x.iter().map(|(k, _)| k).collect();
			let mut ky: Vec<&String> = y.iter().map(|(k, _)| k).collect();
			kx.sort();
			ky.sort();
			kx == ky && x.iter().all(|(k, v)| b.get(k).is_some_and(|w| same_value(v, w)))
		}
		_ => a == b,
	}
}

/// The module against the JS original's records: every call of render-passes.js the module cases hold.
pub fn check(inputs: &Inputs) -> Vec<CaseResult> {
	let cases = match inputs.module_cases("render-passes") {
		Ok(c) => c,
		Err(e) => return vec![CaseResult::differs("render-passes", e)],
	};
	cases
		.iter()
		.enumerate()
		.map(|(i, c)| {
			let name = format!("render-passes #{i} {}({})", c.fn_name, c.args.to_json());
			match one(c) {
				None => CaseResult::same(name),
				Some(why) => CaseResult::differs(name, why),
			}
		})
		.collect()
}
