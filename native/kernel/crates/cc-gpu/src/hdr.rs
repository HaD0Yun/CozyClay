//! Environment pictures: decoding, built-ins, analysis.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-hdr.js 130` (the fields, ids, wrapDegrees, file sniffing and size)
//! - `src/stage-hdr-image.js 116` (halfMapFromFloats, fitMap, mapHorizon, mapBrightest, analyzedMap, decodeRadiance with
//!   three's `HDRLoader.parse`, half-float type)
//! - `src/stage-hdr-builtins.js 107` (the three maps the Studio draws itself)
//! - `src/stage-hdr-map.js 94` (the cache: a built-in is drawn, halved and analysed on first ask; `textureOf`)
//! - `src/stage-hdr-library.js 70` (catalogue and import: page storage, not ported, PORT-PICTURE.md)
//! - three's `DataUtils` (toHalfFloat, fromHalfFloat: table based, truncating)
//!
//! Measured by: module cases stage-hdr.jsonl, stage-hdr-builtins.jsonl, stage-hdr-image.jsonl.
use crate::lights::{arg, js_number, num_of, same_value, to_fixed};
use crate::measure::CaseResult;
use cc_doc::json::Value;

// ---------------------------------------------------------------------------------------------------------------
// three's DataUtils

struct Tables {
	base: [u32; 512],
	shift: [u32; 512],
	mantissa: Vec<u32>,
	exponent: [u32; 64],
	offset: [u32; 64],
}

fn tables() -> &'static Tables {
	static T: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
	T.get_or_init(|| {
		let mut base = [0u32; 512];
		let mut shift = [0u32; 512];
		for i in 0..256usize {
			let e = i as i32 - 127;
			let (b, s) = if e < -27 {
				(0u32, 24u32)
			} else if e < -14 {
				(0x0400u32 >> (-e - 14), (-e - 1) as u32)
			} else if e <= 15 {
				(((e + 15) as u32) << 10, 13)
			} else if e < 128 {
				(0x7c00, 24)
			} else {
				(0x7c00, 13)
			};
			base[i] = b;
			base[i | 0x100] = b | 0x8000;
			shift[i] = s;
			shift[i | 0x100] = s;
		}
		let mut mantissa = vec![0u32; 2048];
		for i in 1..1024u32 {
			let mut m = i << 13;
			let mut e: u32 = 0;
			while m & 0x0080_0000 == 0 {
				m <<= 1;
				e = e.wrapping_sub(0x0080_0000);
			}
			m &= !0x0080_0000;
			e = e.wrapping_add(0x3880_0000);
			mantissa[i as usize] = m | e;
		}
		for i in 1024..2048u32 {
			mantissa[i as usize] = 0x3800_0000 + ((i - 1024) << 13);
		}
		let mut exponent = [0u32; 64];
		for i in 1..31u32 {
			exponent[i as usize] = i << 23;
		}
		exponent[31] = 0x4780_0000;
		exponent[32] = 0x8000_0000;
		for i in 33..63u32 {
			exponent[i as usize] = 0x8000_0000 + ((i - 32) << 23);
		}
		exponent[63] = 0xc780_0000;
		let mut offset = [0u32; 64];
		for (i, o) in offset.iter_mut().enumerate().skip(1) {
			if i != 32 {
				*o = 1024;
			}
		}
		Tables { base, shift, mantissa, exponent, offset }
	})
}

/// three's `DataUtils.toHalfFloat` (clamped to +-65504, mantissa truncated).
pub fn to_half(val: f64) -> u16 {
	let t = tables();
	let v = if val.is_nan() { val } else { val.clamp(-65504.0, 65504.0) };
	let f = (v as f32).to_bits();
	let e = ((f >> 23) & 0x1ff) as usize;
	(t.base[e] + ((f & 0x007f_ffff) >> t.shift[e])) as u16
}

/// three's `DataUtils.fromHalfFloat(val)` of any JS number: `val >> 10` and `val & 0x3ff` take the number as an
/// int32, so a float that is not a half's bits reads as one (a value outside the tables is NaN, as `undefined + x`).
pub fn from_half(val: f64) -> f64 {
	let t = tables();
	let i = crate::lights::to_int32(val);
	let m = i >> 10;
	if !(0..64).contains(&m) {
		return f64::NAN;
	}
	let idx = t.offset[m as usize] as usize + (i & 0x3ff) as usize;
	let bits = t.mantissa[idx].wrapping_add(t.exponent[m as usize]);
	f32::from_bits(bits) as f64
}

// ---------------------------------------------------------------------------------------------------------------
// stage-hdr.js

pub const HDR_FIELDS: [&str; 4] = ["hdr", "hdrRotation", "hdrIntensity", "hdrBackground"];
pub const HDR_BUILTIN_IDS: [&str; 3] = ["builtin:night-street", "builtin:overcast-field", "builtin:studio-softbox"];
pub const HDR_MAX_BYTES: usize = 32 * 1024 * 1024;
pub const HDR_MAX_PIXELS: u64 = 4096 * 4096;

pub fn is_hdr_asset_id(v: &str) -> bool {
	v.len() == 36 && v.starts_with("hdr-") && v[4..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub fn is_builtin_hdr_id(v: &str) -> bool {
	HDR_BUILTIN_IDS.contains(&v)
}
pub fn is_hdr_environment_id(v: &str) -> bool {
	is_builtin_hdr_id(v) || is_hdr_asset_id(v)
}

/// `wrapDegrees`: degrees into [-180, 180).
pub fn wrap_degrees(value: f64) -> f64 {
	(((value + 180.0) % 360.0) + 360.0) % 360.0 - 180.0
}

/// `normalizeHdrFields(source)`.
pub fn normalize_hdr_fields(source: Option<&Value>) -> Value {
	let get = |k: &str| arg(source.and_then(|s| s.get(k)));
	let finite = |k: &str| get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
	Value::Obj(vec![
		("hdr".into(), get("hdr").and_then(Value::as_str).filter(|h| is_hdr_environment_id(h)).map(Value::str).unwrap_or(Value::Null)),
		("hdrRotation".into(), Value::Num(finite("hdrRotation").map(|r| to_fixed(wrap_degrees(r), 3)).unwrap_or(0.0))),
		("hdrIntensity".into(), Value::Num(finite("hdrIntensity").map(|x| 0f64.max(4f64.min(x))).unwrap_or(1.0))),
		("hdrBackground".into(), Value::Bool(get("hdrBackground").and_then(Value::as_bool).unwrap_or(true))),
	])
}

/// `sniffHdrType(bytes)`.
pub fn sniff_hdr_type(bytes: &[u8]) -> Option<&'static str> {
	if bytes.starts_with(b"#?RADIANCE") || bytes.starts_with(b"#?RGBE") {
		return Some("image/vnd.radiance");
	}
	if bytes.starts_with(&[0x76, 0x2f, 0x31, 0x01]) {
		return Some("image/x-exr");
	}
	if bytes.len() >= 4 && bytes[0] == 0x89 && &bytes[1..4] == b"PNG" {
		return Some("image/png");
	}
	if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
		return Some("image/jpeg");
	}
	None
}

// ---------------------------------------------------------------------------------------------------------------
// stage-hdr-builtins.js

const D: f64 = std::f64::consts::PI / 180.0;
pub const BUILTIN_WIDTH: u32 = 1024;
pub const BUILTIN_HEIGHT: u32 = 512;

fn clamp01(v: f64) -> f64 {
	0f64.max(1f64.min(v))
}
fn smooth(v: f64) -> f64 {
	let t = clamp01(v);
	t * t * (3.0 - 2.0 * t)
}
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
	[0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn add(out: &mut [f64; 3], c: [f64; 3], w: f64) {
	if w > 0.0 {
		for i in 0..3 {
			out[i] += c[i] * w;
		}
	}
}
fn imul(a: i32, b: i32) -> i32 {
	a.wrapping_mul(b)
}
fn hash(a: f64, b: f64, seed: i32) -> f64 {
	let (a, b) = (crate::lights::to_int32(a), crate::lights::to_int32(b));
	let mut h = imul(a, 0x27d4eb2d) ^ imul(b, 0x165667b1) ^ imul(seed, 0x9e3779b1u32 as i32);
	h = imul(h ^ ((h as u32) >> 15) as i32, 0x85ebca6bu32 as i32);
	h = imul(h ^ ((h as u32) >> 13) as i32, 0xc2b2ae35u32 as i32);
	((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4294967296.0
}
fn noise(az: f64, knots: f64, seed: i32) -> f64 {
	let x = ((az + 180.0) / 360.0) * knots;
	let i = x.floor();
	let t = smooth(x - i);
	hash(i % knots, 0.0, seed) * (1.0 - t) + hash((i + 1.0) % knots, 0.0, seed) * t
}
fn unit(az: f64, el: f64) -> [f64; 3] {
	[(el * D).cos() * (az * D).cos(), (el * D).sin(), (el * D).cos() * (az * D).sin()]
}
fn spot(dir: [f64; 3], c: [f64; 3], radius: f64) -> f64 {
	((dir[0] * c[0] + dir[1] * c[1] + dir[2] * c[2] - 1.0) / (1.0 - (radius * D).cos())).exp()
}
fn az_delta(az: f64, centre: f64) -> f64 {
	(((az - centre + 180.0) % 360.0) + 360.0) % 360.0 - 180.0
}
struct Panel {
	az: f64,
	el: f64,
	w: f64,
	h: f64,
}
fn panel(az: f64, el: f64, p: &Panel) -> f64 {
	let edge = 1.5;
	smooth((p.w - az_delta(az, p.az).abs() * (p.el * D).cos()) / edge) * smooth((p.h - (el - p.el).abs()) / edge)
}

fn night_street(az: f64, el: f64, dir: [f64; 3]) -> [f64; 3] {
	let (lamp_a, lamp_b, moon) = (unit(42.5, 11.6), unit(-140.5, 12.8), unit(-60.0, 48.0));
	let mut out = if el >= 0.0 { mix([0.03, 0.028, 0.042], [0.004, 0.006, 0.016], (el / 90.0).sqrt()) } else { [0.006, 0.006, 0.0075] };
	if el >= 0.0 {
		let block = ((az + 180.0) / 9.0).floor();
		let roof = 3.0 + 13.0 * hash(block, 1.0, 7) * (0.5 + 0.5 * hash(block, 2.0, 7));
		if el < roof {
			out = [0.007, 0.007, 0.01];
			let column = ((az + 180.0) / 1.1).floor();
			let row = (el / 1.5).floor();
			let lit = hash(column, row, 11);
			let inside = (((az + 180.0) / 1.1) % 1.0 - 0.5).abs() < 0.28 && ((el / 1.5) % 1.0 - 0.5).abs() < 0.24;
			if inside && lit < 0.3 {
				add(&mut out, if lit < 0.2 { [0.42, 0.3, 0.15] } else { [0.2, 0.22, 0.28] }, 1.0);
			}
		}
		add(&mut out, [3.2, 3.4, 3.8], spot(dir, moon, 0.45));
		add(&mut out, [0.03, 0.035, 0.05], spot(dir, moon, 9.0));
	} else {
		for (lamp, az0, a) in [(lamp_a, 42.5, true), (lamp_b, -140.5, false)] {
			let _ = lamp;
			let across = az_delta(az, az0);
			let pool = (-(across * across) / (2.0 * 22.0 * 22.0)).exp() * smooth((-el - 2.0) / 10.0) * (-(0f64.max(-el - 18.0)) / 18.0).exp();
			add(&mut out, [0.09, 0.05, 0.018], pool);
			add(&mut out, [0.6, 0.33, 0.1], (-(across * across) / 4.0).exp() * smooth(-el / 2.0) * (el / 10.0).exp() * if a { 1.0 } else { 0.8 });
		}
	}
	add(&mut out, [70.0, 38.0, 12.0], spot(dir, lamp_a, 1.3));
	add(&mut out, [55.0, 30.0, 9.5], spot(dir, lamp_b, 1.3));
	add(&mut out, [0.9, 0.5, 0.17], spot(dir, lamp_a, 5.0) + 0.8 * spot(dir, lamp_b, 5.0));
	out
}

fn overcast_field(az: f64, el: f64, dir: [f64; 3]) -> [f64; 3] {
	if el < 0.0 {
		let mut out = mix([0.13, 0.155, 0.1], [0.085, 0.125, 0.045], smooth(-el / 25.0));
		// add() only adds a positive weight
		add(&mut out, [0.012, 0.015, 0.004], hash(((az + 180.0) * 2.0).floor(), (-el * 2.0).floor(), 3) - 0.5);
		return out;
	}
	let sun = unit(-118.0, 40.0);
	let mut out = [0.8, 0.83, 0.88].map(|v| v * (1.0 + 2.0 * (el * D).sin()) / 3.0);
	add(&mut out, [0.9, 0.85, 0.74], spot(dir, sun, 14.0));
	let crown = 0.5 + 1.8 * noise(az, 52.0, 5) + 0.7 * noise(az, 225.0, 6);
	if el < crown {
		return mix(out, [0.032, 0.046, 0.028], smooth((crown - el) / 0.25));
	}
	out
}

fn studio_softbox(az: f64, el: f64, dir: [f64; 3]) -> [f64; 3] {
	let key_centre = unit(130.6, 23.5);
	let key = Panel { az: 130.6, el: 23.5, w: 16.0, h: 12.0 };
	let strip = Panel { az: 13.0, el: 15.0, w: 4.0, h: 22.0 };
	let rim = Panel { az: -84.0, el: 19.0, w: 10.0, h: 14.0 };
	let mut out = if el >= 0.0 { [0.018, 0.018, 0.02] } else { mix([0.032, 0.032, 0.034], [0.022, 0.022, 0.024], smooth(-el / 60.0)) };
	add(&mut out, [5.0, 4.9, 4.7], panel(az, el, &key) * (0.92 + 0.08 * spot(dir, key_centre, 8.0)));
	add(&mut out, [2.2, 2.3, 2.5], panel(az, el, &strip));
	add(&mut out, [2.0, 2.0, 2.0], panel(az, el, &rim));
	add(&mut out, [0.5, 0.5, 0.5], smooth((el - 66.0) / 6.0));
	out
}

/// `builtinEnvironmentPixels(id, width, height)`: RGBA float texels (Float32Array), rows from straight down; an
/// unknown id is an error (the JS answers null).
pub fn builtin_pixels(id: &str, width: u32, height: u32) -> Result<Vec<f32>, String> {
	let draw: fn(f64, f64, [f64; 3]) -> [f64; 3] = match id {
		"builtin:night-street" => night_street,
		"builtin:overcast-field" => overcast_field,
		"builtin:studio-softbox" => studio_softbox,
		_ => return Err(format!("no built-in environment {id}")),
	};
	let (w, h) = (width as usize, height as usize);
	let mut data = vec![0f32; w * h * 4];
	for row in 0..h {
		let el = ((row as f64 + 0.5) / h as f64 - 0.5) * 180.0;
		for column in 0..w {
			let az = ((column as f64 + 0.5) / w as f64 - 0.5) * 360.0;
			let r = draw(az, el, unit(az, el));
			let at = (row * w + column) * 4;
			data[at] = 0f64.max(r[0]) as f32;
			data[at + 1] = 0f64.max(r[1]) as f32;
			data[at + 2] = 0f64.max(r[2]) as f32;
			data[at + 3] = 1.0;
		}
	}
	Ok(data)
}

// ---------------------------------------------------------------------------------------------------------------
// stage-hdr-image.js

/// A map as stage-hdr-image.js holds it: `data` the texels as JS numbers (half-float bits in the page; the module
/// cases hand floats, which `fromHalf` reads as int32 bits, ported as it is).
#[derive(Debug, Clone)]
pub struct HdrMap {
	pub width: u32,
	pub height: u32,
	pub data: Vec<f64>,
	/// the map's data is a Uint16Array (fitMap's output, halfMapFromFloats) rather than the input's own array
	pub half: bool,
}

/// `halfMapFromFloats(width, height, floats)`.
pub fn half_map_from_floats(width: u32, height: u32, floats: &[f32]) -> HdrMap {
	HdrMap { width, height, data: floats.iter().map(|&x| to_half(x as f64) as f64).collect(), half: true }
}

/// `fitMap(map, maxWidth)`: rows flipped when the source runs top-down, box filtered by the smallest whole factor
/// that fits.
pub fn fit_map(map: &HdrMap, top_down: bool, max_width: u32) -> HdrMap {
	let (width, height) = (map.width as usize, map.height as usize);
	let factor = 1usize.max((width as f64 / max_width as f64).ceil() as usize);
	if factor == 1 && !top_down {
		return map.clone();
	}
	let w = width / factor;
	let h = 1usize.max(height / factor);
	let mut out = vec![0f64; w * h * 4];
	// a row index as JS computes it: past either end when the map is shorter than the factor (h is at least 1)
	let source_row = |row: usize| if top_down { height as isize - 1 - row as isize } else { row as isize };
	if factor == 1 {
		for row in 0..h {
			let s = source_row(row) as usize * width * 4;
			for i in 0..width * 4 {
				// a Uint16Array keeps the low 16 bits of what is set into it; `subarray` stops at the data's end (a
				// decoded file can hold fewer texels than its header says), the rest of `out` stays 0
				let Some(&x) = map.data.get(s + i) else { break };
				out[row * width * 4 + i] = (crate::lights::to_int32(x) as u16) as f64;
			}
		}
		return HdrMap { width: w as u32, height: h as u32, data: out, half: true };
	}
	let area = (factor * factor) as f64;
	for row in 0..h {
		for column in 0..w {
			let mut sum = [0f64; 4];
			for dy in 0..factor {
				let base = (source_row(row * factor + dy) * width as isize + (column * factor) as isize) * 4;
				for i in 0..factor * 4 {
					// a read past the Uint16Array is undefined, which fromHalfFloat takes as 0 (`undefined >> 10`)
					let at = base + i as isize;
					sum[i & 3] += from_half(if at >= 0 { map.data.get(at as usize).copied().unwrap_or(0.0) } else { 0.0 });
				}
			}
			for c in 0..4 {
				out[(row * w + column) * 4 + c] = to_half(sum[c] / area) as f64;
			}
		}
	}
	HdrMap { width: w as u32, height: h as u32, data: out, half: true }
}

/// `mapHorizon(map)`: mean linear RGB within 3 degrees of the horizon.
pub fn map_horizon(map: &HdrMap) -> [f64; 3] {
	let (width, height) = (map.width as usize, map.height as usize);
	let band = 1f64.max(crate::lights::js_round((3.0 / 180.0) * height as f64)) as usize;
	let first = (height / 2).saturating_sub(band);
	let last = height.min((height as f64 / 2.0).ceil() as usize + band);
	let mut sum = [0f64; 3];
	for row in first..last {
		let mut i = row * width * 4;
		while i < (row + 1) * width * 4 {
			for c in 0..3 {
				sum[c] += from_half(map.data[i + c]);
			}
			i += 4;
		}
	}
	sum.map(|v| to_fixed(v / ((last - first) * width) as f64, 5))
}

/// `mapBrightest(map)`: the direction of the map's brightest light.
pub fn map_brightest(map: &HdrMap) -> [f64; 3] {
	let (width, height) = (map.width as usize, map.height as usize);
	let mut luma = vec![0f32; width * height];
	let mut peak = 0f64;
	for (i, l) in luma.iter_mut().enumerate() {
		*l = (0.2126 * from_half(map.data[i * 4]) + 0.7152 * from_half(map.data[i * 4 + 1]) + 0.0722 * from_half(map.data[i * 4 + 2])) as f32;
		// peak = Math.max(peak, (luma[i] = x)): the assignment's value is x itself, before the f32 store
		let x = 0.2126 * from_half(map.data[i * 4]) + 0.7152 * from_half(map.data[i * 4 + 1]) + 0.0722 * from_half(map.data[i * 4 + 2]);
		peak = if x.is_nan() || peak.is_nan() { f64::NAN } else { peak.max(x) };
	}
	let mut sum = [0f64; 3];
	for (i, &l) in luma.iter().enumerate() {
		if (l as f64) < 0.9 * peak {
			continue;
		}
		let az = (((i % width) as f64 + 0.5) / width as f64 - 0.5) * 2.0 * std::f64::consts::PI;
		let el = (((i / width) as f64 + 0.5) / height as f64 - 0.5) * std::f64::consts::PI;
		let cos = el.cos();
		sum[0] += cos * cos * az.cos();
		sum[1] += cos * el.sin();
		sum[2] += cos * cos * az.sin();
	}
	let length = {
		let h = sum[0].hypot(sum[1]).hypot(sum[2]);
		if h == 0.0 || h.is_nan() {
			1.0
		} else {
			h
		}
	};
	sum.map(|v| {
		let x = to_fixed(v / length, 2);
		if x == 0.0 || x.is_nan() {
			0.0
		} else {
			x
		}
	})
}

/// `analyzedMap(map)`: the map with its horizon colour and brightest direction.
pub fn analyzed_map(map: &HdrMap) -> (HdrMap, [f64; 3], [f64; 3]) {
	(map.clone(), map_horizon(map), map_brightest(map))
}

/// three's `HDRLoader.parse` (half-float type) of a Radiance RGBE file: (width, height, half-float bits).
pub fn hdr_loader_parse(bytes: &[u8]) -> Result<(u32, u32, Vec<u16>), String> {
	let mut pos = 0usize;
	// fgets: a line up to "\n" (bytes as chars), false at the end
	let fgets = |pos: &mut usize| -> Option<String> {
		let rest = &bytes[(*pos).min(bytes.len())..];
		let i = rest.iter().position(|&b| b == b'\n')?;
		let line: String = rest[..i].iter().map(|&b| b as char).collect();
		*pos += i + 1;
		Some(line)
	};
	let read_err = |m: &str| format!("THREE.HDRLoader: Read Error: {m}");
	let fmt_err = |m: &str| format!("THREE.HDRLoader: Bad File Format: {m}");
	let first = if pos >= bytes.len() { None } else { fgets(&mut pos) };
	let first = first.filter(|l| !l.is_empty()).ok_or_else(|| read_err("no header found"))?;
	let magic = first.strip_prefix("#?").map(|r| r.split(char::is_whitespace).next().unwrap_or("")).unwrap_or("");
	if magic.is_empty() {
		return Err(fmt_err("bad initial token"));
	}
	let (mut has_format, mut dims) = (false, None::<(u32, u32)>);
	while let Some(line) = fgets(&mut pos) {
		if line.starts_with('#') {
			continue;
		}
		let t = line.trim();
		if let Some(f) = t.strip_prefix("FORMAT=") {
			if !f.is_empty() && !f.contains(char::is_whitespace) {
				has_format = true;
			}
		}
		let words: Vec<&str> = t.split_whitespace().collect();
		if words.len() == 4 && words[0] == "-Y" && words[2] == "+X" {
			if let (Ok(h), Ok(w)) = (words[1].parse::<u32>(), words[3].parse::<u32>()) {
				dims = Some((w, h));
			}
		}
		if has_format && dims.is_some() {
			break;
		}
	}
	if !has_format {
		return Err(fmt_err("missing format specifier"));
	}
	let (w, h) = dims.ok_or_else(|| fmt_err("missing image size specifier"))?;
	let buf = &bytes[pos.min(bytes.len())..];
	let rgbe: Vec<u8> = if !(8..=0x7fff).contains(&w) || buf.len() < 4 || buf[0] != 2 || buf[1] != 2 || buf[2] & 0x80 != 0 {
		buf.to_vec()
	} else {
		if w != ((buf[2] as u32) << 8 | buf[3] as u32) {
			return Err(fmt_err("wrong scanline width"));
		}
		let mut data = vec![0u8; 4 * (w * h) as usize];
		let (mut offset, mut p) = (0usize, 0usize);
		let end = 4 * w as usize;
		let mut line = vec![0u8; end];
		let mut left = h;
		while left > 0 && p < buf.len() {
			if p + 4 > buf.len() {
				return Err(read_err(""));
			}
			let s = &buf[p..p + 4];
			p += 4;
			if s[0] != 2 || s[1] != 2 || ((s[2] as u32) << 8 | s[3] as u32) != w {
				return Err(fmt_err("bad rgbe scanline format"));
			}
			let mut ptr = 0usize;
			while ptr < end && p < buf.len() {
				let mut count = buf[p] as usize;
				p += 1;
				let run = count > 128;
				if run {
					count -= 128;
				}
				if count == 0 || ptr + count > end {
					return Err(fmt_err("bad scanline data"));
				}
				if run {
					let b = buf.get(p).copied().unwrap_or(0);
					p += 1;
					for _ in 0..count {
						line[ptr] = b;
						ptr += 1;
					}
				} else {
					let take = count.min(buf.len() - p);
					line[ptr..ptr + take].copy_from_slice(&buf[p..p + take]);
					ptr += count;
					p += count;
				}
			}
			for i in 0..w as usize {
				for c in 0..4 {
					data[offset + c] = line[i + c * w as usize];
				}
				offset += 4;
			}
			left -= 1;
		}
		data
	};
	// numElements = length / 4 is fractional for a flat buffer whose length is not a multiple of 4: the half array
	// then holds exactly `length` elements and the last, partial texel reads undefined bytes (NaN); writes past the
	// array's end are dropped
	let len = rgbe.len();
	let mut out = vec![0u16; len];
	let byte = |i: usize| rgbe.get(i).map(|&b| b as f64).unwrap_or(f64::NAN);
	for j in 0..len.div_ceil(4) {
		let scale = 2f64.powf(byte(j * 4 + 3) - 128.0) / 255.0;
		for c in 0..4 {
			if j * 4 + c >= len {
				break;
			}
			out[j * 4 + c] = if c == 3 {
				to_half(1.0)
			} else {
				let v = byte(j * 4 + c) * scale;
				to_half(if v.is_nan() { f64::NAN } else { v.min(65504.0) })
			};
		}
	}
	Ok((w, h, out))
}

/// `decodeRadiance(bytes)`: a Radiance file as the fitted map (rows from straight down), RGBA floats of its halves.
pub fn decode_radiance(bytes: &[u8]) -> Result<(u32, u32, Vec<f32>), String> {
	let (m, _, _) = decode_radiance_map(bytes)?;
	Ok((m.width, m.height, m.data.iter().map(|&x| from_half(x) as f32).collect()))
}

/// `decodeRadiance` as the page keeps it: the half-float map, its horizon and brightest direction.
pub fn decode_radiance_map(bytes: &[u8]) -> Result<(HdrMap, [f64; 3], [f64; 3]), String> {
	let (w, h, data) = hdr_loader_parse(bytes)?;
	let map = HdrMap { width: w, height: h, data: data.iter().map(|&x| x as f64).collect(), half: true };
	Ok(analyzed_map(&fit_map(&map, true, 2048)))
}

/// The built-in map as stage-hdr-map.js caches it: drawn, halved, analysed.
pub fn builtin_map(id: &str) -> Result<(HdrMap, [f64; 3], [f64; 3]), String> {
	let px = builtin_pixels(id, BUILTIN_WIDTH, BUILTIN_HEIGHT)?;
	Ok(analyzed_map(&half_map_from_floats(BUILTIN_WIDTH, BUILTIN_HEIGHT, &px)))
}

/// A map's texels as floats for a draw list (`frame::FloatTexture`: RGBA, rows top first; the map's row 0 is v = 0,
/// three's DataTexture with flipY false): what the page hands three as the scene's environment or backdrop.
pub fn map_float_texture(map: &HdrMap) -> crate::frame::FloatTexture {
	let (w, h) = (map.width as usize, map.height as usize);
	let n = if w * h > 0 { map.data.len() / (w * h) } else { 4 };
	let texel = |x: f64| if map.half { from_half(x) as f32 } else { x as f32 };
	let mut rgba = Vec::with_capacity(w * h * 4);
	for row in (0..h).rev() {
		for x in 0..w {
			let i = (row * w + x) * n;
			for c in 0..4 {
				rgba.push(if c < n { texel(map.data[i + c]) } else { 1.0 });
			}
			if n == 3 {
				*rgba.last_mut().unwrap() = 1.0;
			}
		}
	}
	crate::frame::FloatTexture { width: map.width, height: map.height, rgba }
}

/// The same map as an RGBA8 texture, its floats clamped to 0..1 (as `from_trace` reads a float texture), linear,
/// clamped and filtered linearly: the backdrop a draw list carries in `Look::background`.
pub fn map_rgba8_texture(map: &HdrMap) -> crate::frame::Texture {
	let f = map_float_texture(map);
	let rgba = f.rgba.iter().map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8).collect();
	crate::frame::Texture { width: f.width, height: f.height, rgba, srgb: false, wrap: [crate::frame::Wrap::Clamp, crate::frame::Wrap::Clamp], filter: crate::frame::Filter::Linear, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 }
}

// ---------------------------------------------------------------------------------------------------------------
// The check

/// Typed arrays compared element by element (floats by `same_num`, integers exactly).
fn same_typed(mine: &(String, Vec<u8>), js: &Value) -> Option<String> {
	let Some((kind, bytes)) = crate::cases::typed_bytes(js) else { return Some("the JS answer is not a typed array".into()) };
	if kind != mine.0 {
		return Some(format!("array {} vs {kind}", mine.0));
	}
	if bytes.len() != mine.1.len() {
		return Some(format!("byte length {} vs {}", mine.1.len(), bytes.len()));
	}
	if kind == "Float32Array" {
		let f = |b: &[u8], i: usize| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()) as f64;
		(0..bytes.len() / 4).find(|&i| !crate::measure::same_num(f(&mine.1, i), f(&bytes, i))).map(|i| format!("[{i}] {} vs {}", f(&mine.1, i), f(&bytes, i)))
	} else {
		mine.1.iter().zip(&bytes).position(|(a, b)| a != b).map(|i| format!("byte {i} {} vs {}", mine.1[i], bytes[i]))
	}
}

/// A map handed to a module case: `{ width, height, data: Uint16Array, topDown }`.
fn map_arg(v: &Value) -> Option<(HdrMap, bool)> {
	let (_, b) = crate::cases::typed_bytes(v.get("data")?)?;
	let data = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as f64).collect();
	let top_down = v.get("topDown").and_then(Value::as_bool).unwrap_or(false);
	Some((HdrMap { width: v.get("width").and_then(num_of)? as u32, height: v.get("height").and_then(num_of)? as u32, data, half: true }, top_down))
}

fn f32_bytes(v: &[f32]) -> (String, Vec<u8>) {
	("Float32Array".into(), v.iter().flat_map(|x| x.to_le_bytes()).collect())
}
fn u16_bytes(v: &[f64]) -> (String, Vec<u8>) {
	("Uint16Array".into(), v.iter().flat_map(|&x| (crate::lights::to_int32(x) as u16).to_le_bytes()).collect())
}

/// The module against the JS original's records (tests/traces.rs runs it).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let mut out = vec![];
	for module in ["stage-hdr", "stage-hdr-builtins", "stage-hdr-image"] {
		let cases = match inputs.module_cases(module) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(module, e));
				continue;
			}
		};
		for (i, c) in cases.iter().enumerate() {
			let a = c.args.as_arr().unwrap_or(&[]);
			let o = c.out.clone().unwrap_or(Value::Null);
			let id = a.first().and_then(Value::as_str).unwrap_or("");
			let why = match c.fn_name.as_str() {
				"wrapDegrees" => same_value(&Value::Num(wrap_degrees(js_number(a.first()))), &o, "out"),
				"normalizeHdrFields" => same_value(&normalize_hdr_fields(arg(a.first())), &o, "out"),
				"builtinEnvironmentPixels" => {
					let (w, h) = (a.get(1).and_then(num_of).unwrap_or(BUILTIN_WIDTH as f64) as u32, a.get(2).and_then(num_of).unwrap_or(BUILTIN_HEIGHT as f64) as u32);
					match builtin_pixels(id, w, h) {
						Ok(px) => same_typed(&f32_bytes(&px), &o),
						Err(e) => (!o.is_null()).then_some(e),
					}
				}
				"halfMapFromFloats" => {
					let (w, h) = (a.first().and_then(num_of).unwrap_or(0.0) as u32, a.get(1).and_then(num_of).unwrap_or(0.0) as u32);
					match a.get(2).and_then(crate::cases::typed_bytes) {
						Some((_, b)) => {
							let floats: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
							same_typed(&u16_bytes(&half_map_from_floats(w, h, &floats).data), o.get("data").unwrap_or(&Value::Null))
						}
						None => Some("no floats in the case".into()),
					}
				}
				"fitMap" | "mapHorizon" | "mapBrightest" if a.first().map(|v| v.get("data").is_some()).unwrap_or(false) => match map_arg(a.first().unwrap()) {
					Some((map, top_down)) => match c.fn_name.as_str() {
						"fitMap" => {
							let max = a.get(1).and_then(num_of).unwrap_or(2048.0) as u32;
							let m = fit_map(&map, top_down, max);
							same_value(&Value::Num(m.width as f64), o.get("width").unwrap_or(&Value::Null), "width")
								.or_else(|| same_value(&Value::Num(m.height as f64), o.get("height").unwrap_or(&Value::Null), "height"))
								.or_else(|| same_typed(&u16_bytes(&m.data), o.get("data").unwrap_or(&Value::Null)))
						}
						"mapHorizon" => same_value(&Value::Arr(map_horizon(&map).iter().map(|x| Value::Num(*x)).collect()), &o, "out"),
						_ => same_value(&Value::Arr(map_brightest(&map).iter().map(|x| Value::Num(*x)).collect()), &o, "out"),
					},
					None => Some("no map in the case".into()),
				},
				"sniffHdrType" => match a.first().and_then(crate::cases::typed_bytes) {
					Some((_, b)) => same_value(&sniff_hdr_type(&b).map(|t| Value::Str(t.into())).unwrap_or(Value::Null), &o, "out"),
					None => Some("no bytes in the case".into()),
				},
				"decodeRadiance" => match a.first().and_then(crate::cases::typed_bytes) {
					Some((_, b)) => match (decode_radiance_map(&b), &c.threw) {
						(Ok((m, horizon, brightest)), None) => same_value(&Value::Num(m.width as f64), o.get("width").unwrap_or(&Value::Null), "width")
							.or_else(|| same_value(&Value::Num(m.height as f64), o.get("height").unwrap_or(&Value::Null), "height"))
							.or_else(|| same_typed(&u16_bytes(&m.data), o.get("data").unwrap_or(&Value::Null)))
							.or_else(|| same_value(&Value::Arr(horizon.iter().map(|x| Value::Num(*x)).collect()), o.get("horizon").unwrap_or(&Value::Null), "horizon"))
							.or_else(|| same_value(&Value::Arr(brightest.iter().map(|x| Value::Num(*x)).collect()), o.get("brightest").unwrap_or(&Value::Null), "brightest")),
						(Err(e), Some(t)) => (e != *t).then(|| format!("threw {e:?} vs {t:?}")),
						(Ok(_), Some(t)) => Some(format!("decoded where the JS threw {t:?}")),
						(Err(e), None) => Some(format!("threw {e:?} where the JS decoded")),
					},
					None => Some("no bytes in the case".into()),
				},
				"analyzedMap" | "fitMap" => match builtin_pixels(id, BUILTIN_WIDTH, BUILTIN_HEIGHT) {
					// the module case hands the Float32Array of the built-in as `data`, not its halves
					Ok(px) => {
						let map = HdrMap { width: BUILTIN_WIDTH, height: BUILTIN_HEIGHT, data: px.iter().map(|&x| x as f64).collect(), half: false };
						if c.fn_name == "fitMap" {
							let max = a.get(1).and_then(num_of).unwrap_or(2048.0) as u32;
							let m = fit_map(&map, false, max);
							let dims = same_value(&Value::Num(m.width as f64), o.get("width").unwrap_or(&Value::Null), "width").or_else(|| same_value(&Value::Num(m.height as f64), o.get("height").unwrap_or(&Value::Null), "height"));
							dims.or_else(|| if m.half { same_typed(&u16_bytes(&m.data), o.get("data").unwrap_or(&Value::Null)) } else { same_typed(&f32_bytes(&px), o.get("data").unwrap_or(&Value::Null)) })
						} else {
							let (m, horizon, brightest) = analyzed_map(&map);
							same_typed(&f32_bytes(&px), o.get("data").unwrap_or(&Value::Null))
								.or_else(|| same_value(&Value::Num(m.width as f64), o.get("width").unwrap_or(&Value::Null), "width"))
								.or_else(|| same_value(&Value::Arr(horizon.iter().map(|x| Value::Num(*x)).collect()), o.get("horizon").unwrap_or(&Value::Null), "horizon"))
								.or_else(|| same_value(&Value::Arr(brightest.iter().map(|x| Value::Num(*x)).collect()), o.get("brightest").unwrap_or(&Value::Null), "brightest"))
						}
					}
					Err(e) => Some(e),
				},
				other => Some(format!("no port of {other}")),
			};
			out.push(CaseResult { case: format!("{module} #{i} {}", c.fn_name), differs: why });
		}
	}
	// self check of the page's path (no JS record holds one): a built-in drawn, halved and analysed gives the
	// brightest direction stage-hdr.js HDR_BUILTINS states for it
	for (id, want) in [("builtin:night-street", [0.72, 0.2, 0.66]), ("builtin:overcast-field", [-0.35, 0.66, -0.67]), ("builtin:studio-softbox", [-0.6, 0.4, 0.7])] {
		let why = match builtin_map(id) {
			Ok((_, _, b)) => (b.iter().zip(want).any(|(x, y)| (x - y).abs() > 1e-9)).then(|| format!("brightest {b:?} vs the catalogue's {want:?}")),
			Err(e) => Some(e),
		};
		out.push(CaseResult { case: format!("builtin map {id} (page path, against HDR_BUILTINS.brightest)"), differs: why });
	}
	out
}
