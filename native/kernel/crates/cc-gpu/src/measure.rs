//! "The same" (PORT-FULL.md, pass line; PORT-PICTURE.md): numbers, pictures, and one result per checked case. Map
//! file: lanes use it, never change it. `tools/oracle/picture/compare.mjs` measures PNG frames by the same rule.

/// Numbers: `|a - b| <= 1e-5 * max(1, |a|, |b|)`, NaN only with NaN, infinities exactly.
pub fn same_num(a: f64, b: f64) -> bool {
	if a.is_nan() || b.is_nan() {
		return a.is_nan() && b.is_nan();
	}
	if a.is_infinite() || b.is_infinite() {
		return a == b;
	}
	(a - b).abs() <= 1e-5 * 1f64.max(a.abs()).max(b.abs())
}

/// The first index where two number lists differ by `same_num`, or a length difference.
pub fn first_num_diff(a: &[f64], b: &[f64]) -> Option<String> {
	if a.len() != b.len() {
		return Some(format!("length {} vs {}", a.len(), b.len()));
	}
	a.iter().zip(b).position(|(x, y)| !same_num(*x, *y)).map(|i| format!("[{i}] {} vs {}", a[i], b[i]))
}

/// A picture measured against its reference (both RGBA8, same size, rows in the same order).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureMeasure {
	/// share of pixels whose largest channel difference is at most 8 of 255
	pub le8: f64,
	/// mean of the largest channel difference, of 255
	pub mean: f64,
	pub max: u8,
}

impl PictureMeasure {
	/// The pass line: at least 99 % of pixels within 8 and a mean of at most 2.
	pub fn pass(&self) -> bool {
		self.le8 >= 0.99 && self.mean <= 2.0
	}
}

pub fn picture(a: &[u8], b: &[u8]) -> Option<PictureMeasure> {
	if a.len() != b.len() || a.len() % 4 != 0 || a.is_empty() {
		return None;
	}
	let (mut le8, mut sum, mut max) = (0usize, 0u64, 0u8);
	for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
		let d = (0..4).map(|c| p[c].abs_diff(q[c])).max().unwrap();
		if d <= 8 {
			le8 += 1;
		}
		sum += d as u64;
		max = max.max(d);
	}
	let n = (a.len() / 4) as f64;
	Some(PictureMeasure { le8: le8 as f64 / n, mean: sum as f64 / n, max })
}

/// Rows bottom up (GL read-back) to rows top down, in place.
pub fn flip_rows(rgba: &mut [u8], width: u32, height: u32) {
	let stride = width as usize * 4;
	for y in 0..height as usize / 2 {
		let (top, rest) = rgba.split_at_mut((height as usize - 1 - y) * stride);
		top[y * stride..(y + 1) * stride].swap_with_slice(&mut rest[..stride]);
	}
}

/// One checked case of a module against the JS original's record.
#[derive(Debug, Clone)]
pub struct CaseResult {
	/// `<doc>/<capture name>` and what in it (an object id, a light, a pass)
	pub case: String,
	/// None: the same; Some(why): the first difference
	pub differs: Option<String>,
}

impl CaseResult {
	pub fn same(case: impl Into<String>) -> CaseResult {
		CaseResult { case: case.into(), differs: None }
	}
	pub fn differs(case: impl Into<String>, why: impl Into<String>) -> CaseResult {
		CaseResult { case: case.into(), differs: Some(why.into()) }
	}
}
