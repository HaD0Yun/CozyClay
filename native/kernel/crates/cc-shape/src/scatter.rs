//! `src/sculpt-scatter.js` (124 lines). Lane shapes-surface.
//! A scatter part as instances of one item: matrices fitted inside the part's size, and their fitted bounds.

use crate::buffer::{Box3, Geometry};
use crate::noise::{is_mirror_copy, part_seed, Seed, SeededRandom};
use crate::scatter_items::scatter_item;
use crate::three_quaternion::{compose, from_axis_angle, from_unit_vectors, multiply, Quat};
use crate::Json;

const PI: f64 = std::f64::consts::PI;
const UP: [f64; 3] = [0.0, 1.0, 0.0];
const SIDE: [f64; 3] = [1.0, 0.0, 0.0];
const DEG: f64 = PI / 180.0;
/// Extra lean on a shell, in degrees.
const SHELL_LEAN: f64 = 25.0;
/// The R2 sequence's steps (1/g, 1/g² for the plastic number g).
const R2: [f64; 2] = [0.7548776662466927, 0.5698402909980532];

/// What `scatterMesh(part, material)` builds: the item's geometry, the instance matrices (16 floats each, as
/// `instanceMatrix.array`) and the bounding box it sets.
#[derive(Clone, Debug)]
pub struct Scatter {
	pub geometry: Geometry,
	pub count: usize,
	pub matrices: Vec<f32>,
	pub bounding_box: Box3,
}

/// A part's id (`part.id`).
pub(crate) fn part_id(part: &Json) -> &str {
	part.get("id").and_then(Json::as_str).unwrap_or("")
}

/// A recipe seed as `partSeed` reads it: a word, a number, or `undefined` (NaN in the arithmetic).
pub(crate) fn seed_of(value: Option<&Json>) -> Seed {
	match value {
		Some(Json::Str(word)) => Seed::Word(word.clone()),
		Some(v) => Seed::Num(v.as_f64().unwrap_or(f64::NAN)),
		None => Seed::Num(f64::NAN),
	}
}

/// `part.size` as three numbers.
pub(crate) fn part_size(part: &Json) -> [f64; 3] {
	let mut s = [f64::NAN; 3];
	if let Some(a) = part.get("size").and_then(Json::as_arr) {
		for (k, v) in a.iter().take(3).enumerate() {
			s[k] = v.as_f64().unwrap_or(f64::NAN);
		}
	}
	s
}

/// JS `Math.min` over numbers (NaN if any is NaN).
pub(crate) fn js_min(values: &[f64]) -> f64 {
	let mut m = f64::INFINITY;
	for &v in values {
		if v.is_nan() {
			return f64::NAN;
		}
		if v < m || (v == 0.0 && m == 0.0 && v.is_sign_negative()) {
			m = v;
		}
	}
	m
}

/// JS `Math.max` over numbers (NaN if any is NaN).
pub(crate) fn js_max(values: &[f64]) -> f64 {
	let mut m = f64::NEG_INFINITY;
	for &v in values {
		if v.is_nan() {
			return f64::NAN;
		}
		if v > m || (v == 0.0 && m == 0.0 && m.is_sign_negative()) {
			m = v;
		}
	}
	m
}

/// `MathUtils.clamp(value, min, max)`.
pub(crate) fn clamp(value: f64, min: f64, max: f64) -> f64 {
	js_max(&[min, js_min(&[max, value])])
}

/// Surface area of an ellipsoid (Knud Thomsen, within about 1%).
fn ellipsoid_area(a: f64, b: f64, c: f64) -> f64 {
	let p = 1.6075;
	4.0 * PI * cc_doc::math::pow((cc_doc::math::pow(a * b, p) + cc_doc::math::pow(a * c, p) + cc_doc::math::pow(b * c, p)) / 3.0, 1.0 / p)
}

/// A point on the ellipsoid with semi-axes `axes`, area-uniform, and its outward normal.
fn shell_point(axes: [f64; 3], random: &mut SeededRandom) -> ([f64; 3], [f64; 3]) {
	let [a, b, c] = axes;
	let least = js_min(&[a, b, c]);
	let mut tries = 0;
	loop {
		let y = random.next() * 2.0 - 1.0;
		let angle = random.next() * 2.0 * PI;
		let r = (1.0 - y * y).sqrt();
		let (dx, dz) = (r * cc_doc::math::cos(angle), r * cc_doc::math::sin(angle));
		let normal = [dx / a, y / b, dz / c];
		let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
		if random.next() <= length * least || tries >= 32 {
			return ([dx * a, y * b, dz * c], crate::buffer::normalize(normal));
		}
		tries += 1;
	}
}

/// The box (low, high per axis) of `points` turned by `q` and scaled, around the item's origin.
fn turned_extent(points: &[f64], q: Quat, scale: f64, low: &mut [f64; 3], high: &mut [f64; 3]) {
	*low = [f64::INFINITY; 3];
	*high = [f64::NEG_INFINITY; 3];
	let [qx, qy, qz, qw] = q;
	for p in points.chunks_exact(3) {
		let (x, y, z) = (p[0], p[1], p[2]);
		let (tx, ty, tz) = (2.0 * (qy * z - qz * y), 2.0 * (qz * x - qx * z), 2.0 * (qx * y - qy * x));
		let r = [(x + qw * tx + qy * tz - qz * ty) * scale, (y + qw * ty + qz * tx - qx * tz) * scale, (z + qw * tz + qx * ty - qy * tx) * scale];
		for k in 0..3 {
			if r[k] < low[k] {
				low[k] = r[k];
			}
			if r[k] > high[k] {
				high[k] = r[k];
			}
		}
	}
}

/// `scatterMesh(part, material)`.
pub fn scatter_mesh(part: &Json) -> Scatter {
	let item = scatter_item(part.get("item").and_then(Json::as_str).unwrap_or(""));
	let count = part.get("count").and_then(Json::as_f64).unwrap_or(0.0);
	let n = if count > 0.0 { count as usize } else { 0 };
	let size = part_size(part);
	let half = size.map(|v| v / 2.0);
	let mut random = SeededRandom::new(part_seed(part_id(part), &seed_of(part.get("seed")), 0.0) as f64);
	let shell = part.get("spread").and_then(Json::as_str) == Some("shell");
	let (min, max) = (item.bounding_box.min, item.bounding_box.max);
	let height = max[1] - min[1];
	let length = js_max(&[max[0] - min[0], max[2] - min[2]]);
	let points = &item.points;
	let spacing = ((if shell { ellipsoid_area(half[0], half[1], half[2]) } else { size[0] * size[2] }) / count).sqrt();
	let nominal = if !shell && item.stand { size[1] / height } else { (item.cover * spacing) / (if item.stand { height } else { length }) };
	let lean = (item.tilt + if shell { SHELL_LEAN } else { 0.0 }) * DEG;
	let outward = nominal * (if item.stand { height } else { height + 0.5 * length * cc_doc::math::sin(lean) }) * 0.85;
	let axes = half.map(|h| js_max(&[h - outward, h * 0.35]));
	let start = [random.next(), random.next()];
	let jitter = 0.35 / count.sqrt();
	let mut bounds = Box3::empty();
	let (mut low, mut high) = ([0.0; 3], [0.0; 3]);
	let mut matrices = vec![0f32; n * 16];
	let mirror = is_mirror_copy(part_id(part));
	for i in 0..n {
		let (mut point, up) = if shell {
			shell_point(axes, &mut random)
		} else {
			let u = (start[0] + i as f64 * R2[0]) % 1.0 + (random.next() - 0.5) * jitter;
			let v = (start[1] + i as f64 * R2[1]) % 1.0 + (random.next() - 0.5) * jitter;
			([(u - 0.5) * size[0], -half[1], (v - 0.5) * size[2]], UP)
		};
		let mut scale = nominal * (0.6 + 0.4 * random.next());
		let spin = from_axis_angle(UP, random.next() * 2.0 * PI);
		let tilt = from_axis_angle(SIDE, random.next() * lean);
		let mut turn = multiply(multiply(from_unit_vectors(UP, up), tilt), spin);
		turned_extent(points, turn, scale, &mut low, &mut high);
		let mut fits = vec![1.0];
		for axis in 0..3 {
			fits.push((2.0 * half[axis] * 0.999) / (high[axis] - low[axis]));
		}
		let fit = js_min(&fits);
		scale *= fit;
		for axis in 0..3 {
			let (lo, hi) = (low[axis] * fit, high[axis] * fit);
			let value = if !shell && axis == 1 { -half[1] - lo } else { clamp(point[axis], -half[axis] - lo, half[axis] - hi) };
			point[axis] = value;
			bounds.min[axis] = js_min(&[bounds.min[axis], value + lo]);
			bounds.max[axis] = js_max(&[bounds.max[axis], value + hi]);
		}
		if mirror {
			point[0] = -point[0];
			turn = [turn[0], -turn[1], -turn[2], turn[3]];
		}
		let m = compose(point, turn, [scale, scale, scale]);
		for k in 0..16 {
			matrices[i * 16 + k] = m[k] as f32;
		}
	}
	if mirror {
		let (a, b) = (bounds.min[0], bounds.max[0]);
		bounds.min[0] = -b;
		bounds.max[0] = -a;
	}
	Scatter { geometry: item.geometry, count: n, matrices, bounding_box: bounds }
}
