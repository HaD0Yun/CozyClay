//! Picture cutouts without a model: port of the pixel arithmetic of `src/matte.js` (the background grown from the frame
//! edges or from clicked points through colours close to it, the paint layer, the rim trim, the feather, the edge
//! clean-up, the box and the crop, a mask to and from its picture) and of `src/matte-editor.js` (the preview's base
//! colours, the violet composite, the layer, its strokes and its history). The browser's parts stay JS: decoding a
//! picture, PNG encoding, the asset record and its hash (src/matte.js), and the editor's canvas, pointer, zoom and pan
//! (src/matte-editor.js), which keeps one editor of this module open per loaded picture.
//!
//! A mask holds 1 for background and 0 for keep, one cell per pixel. A paint layer is signed: positive forces
//! background, negative forces keep, zero leaves the grown mask alone.
//!
//! Editor methods (JSON, `editor` the id `open` answered):
//! - `matte.stroke` { editor, value }: a stroke starts (value 1 paints, 0 erases).
//! - `matte.dab` { editor, x, y, radius }: one disc of the stroke at full-resolution (x, y); answers the cells changed.
//! - `matte.finish` { editor, tolerance }: the stroke ends by growing the colour region from every point it touched
//!   (an erase fenced to what was marked before it); answers whether the layer changed.
//! - `matte.auto` { editor, tolerance }: the grown background added to the layer; answers the cells added.
//! - `matte.clear` { editor }, `matte.step` { editor, by: -1 | 1 } (undo, redo; answers whether it moved).
//! - `matte.stats` { editor }: `{ painted, coverage, canUndo, canRedo }`.
use cc_doc::json::Value;
use cc_motion::math::round;
use std::cell::RefCell;
use std::collections::HashMap;

pub const METHODS: [&str; 7] = ["matte.stroke", "matte.dab", "matte.finish", "matte.auto", "matte.clear", "matte.step", "matte.stats"];

/// The RGB distance between black and white: tolerances are fractions of it.
const MAX_COLOUR_DISTANCE: f64 = 441.67;
/// A step between neighbours may only be this share of the global radius.
const LOCAL_SHARE: f64 = 0.42;
/// A border colour group counts as background only when it is this common relative to the most common one.
const SEED_SHARE: f64 = 0.2;
/// Border-touching opaque bits smaller than this share of the frame are frame lines, not the subject.
const EDGE_SPECK_SHARE: f64 = 0.05;
pub const OPAQUE_ALPHA: u8 = 8;
pub const DEFAULT_TOLERANCE: f64 = 0.18;

/// matte-editor.js: the marked colour, the share of the picture under it, the layers kept for undo, the underlay.
pub const MATTE_PURPLE: [f64; 3] = [139.0, 92.0, 246.0];
const PICTURE_SHARE: f64 = 0.38;
pub const MATTE_HISTORY: usize = 7;
const UNDERLAY: [f64; 3] = [26.0, 30.0, 32.0];

/// A store into a Uint8ClampedArray (ToUint8Clamp: NaN is 0, a tie rounds to even).
pub fn clamp_u8(x: f64) -> u8 {
	if x.is_nan() || x <= 0.0 {
		return 0;
	}
	if x >= 255.0 {
		return 255;
	}
	let f = x.floor();
	let r = if x - f > 0.5 {
		f + 1.0
	} else if x - f < 0.5 {
		f
	} else if f % 2.0 == 0.0 {
		f
	} else {
		f + 1.0
	};
	r as u8
}

fn squared_distance(data: &[u8], offset: usize, rgb: [f64; 3]) -> f64 {
	let d = |k: usize| data[offset + k] as f64 - rgb[k];
	d(0) * d(0) + d(1) * d(1) + d(2) * d(2)
}

fn nearest_seed_squared(data: &[u8], offset: usize, seeds: &[[f64; 3]]) -> f64 {
	seeds.iter().map(|s| squared_distance(data, offset, *s)).fold(f64::INFINITY, f64::min)
}

/// borderOffsets: byte offsets of the frame's edge pixels every `stride` pixels (top and bottom rows, then the left
/// and right columns, interleaved as the JS pushes them).
fn border_offsets(width: usize, height: usize, stride: usize) -> Vec<usize> {
	let mut pixels = Vec::new();
	let mut x = 0;
	while x < width {
		pixels.push(x);
		pixels.push((height - 1) * width + x);
		x += stride;
	}
	let mut y = 0;
	while y < height {
		pixels.push(y * width);
		pixels.push(y * width + width - 1);
		y += stride;
	}
	pixels.into_iter().map(|p| p * 4).collect()
}

fn default_stride(width: usize, height: usize) -> usize {
	1f64.max(round(width.min(height) as f64 / 64.0)) as usize
}

fn clamp_index(value: f64, size: usize) -> usize {
	(size as f64 - 1.0).min(0f64.max(round(value))) as usize
}

/// borderSeeds(pixels, points): the seed colours and the byte offsets where growth starts. With points, each point's
/// colour; else the border's colour groups (top four bits of each channel) common enough, each the first colour seen.
pub fn border_seeds(data: &[u8], width: usize, height: usize, points: Option<&[(f64, f64)]>) -> (Vec<[f64; 3]>, Vec<usize>) {
	let colour = |o: usize| [data[o] as f64, data[o + 1] as f64, data[o + 2] as f64];
	if let Some(points) = points.filter(|p| !p.is_empty()) {
		let starts: Vec<usize> = points.iter().map(|&(x, y)| (clamp_index(y, height) * width + clamp_index(x, width)) * 4).collect();
		return (starts.iter().map(|&o| colour(o)).collect(), starts);
	}
	let starts = border_offsets(width, height, default_stride(width, height));
	// (key, count, offset) in first-seen order, as a Map iterates
	let mut groups: Vec<(u32, usize, usize)> = Vec::new();
	let mut index: HashMap<u32, usize> = HashMap::new();
	for &o in &starts {
		let key = (((data[o] >> 4) as u32) << 8) | (((data[o + 1] >> 4) as u32) << 4) | (data[o + 2] >> 4) as u32;
		match index.get(&key) {
			Some(&i) => groups[i].1 += 1,
			None => {
				index.insert(key, groups.len());
				groups.push((key, 1, o));
			}
		}
	}
	let largest = groups.iter().map(|g| g.1).max().unwrap_or(0) as f64;
	let seeds = groups.iter().filter(|g| (g.1 as f64) >= largest * SEED_SHARE).map(|g| colour(g.2)).collect();
	(seeds, starts)
}

/// backgroundMask(pixels, { points, tolerance, within }): the background region as a new mask; `within` fences where
/// it may grow.
pub fn background_mask(data: &[u8], width: usize, height: usize, points: Option<&[(f64, f64)]>, tolerance: f64, within: Option<&[u8]>) -> Vec<u8> {
	let count = width * height;
	let mut mask = vec![0u8; count];
	if count == 0 {
		return mask;
	}
	let (seeds, starts) = border_seeds(data, width, height, points);
	if seeds.is_empty() {
		return mask;
	}
	let global = tolerance * MAX_COLOUR_DISTANCE;
	let global_sq = global * global;
	let local_sq = (global * LOCAL_SHARE).powi(2);
	let allowed = |p: usize| within.is_none_or(|w| w.get(p).is_some_and(|c| *c != 0));
	let mut queue: Vec<usize> = Vec::with_capacity(count);
	for &o in &starts {
		let p = o >> 2;
		if mask[p] != 0 || !allowed(p) || nearest_seed_squared(data, o, &seeds) > global_sq {
			continue;
		}
		mask[p] = 1;
		queue.push(p);
	}
	let mut head = 0;
	while head < queue.len() {
		let pixel = queue[head];
		head += 1;
		let x = pixel % width;
		let mut next = [None; 4];
		if x > 0 {
			next[0] = Some(pixel - 1);
		}
		if x < width - 1 {
			next[1] = Some(pixel + 1);
		}
		if pixel >= width {
			next[2] = Some(pixel - width);
		}
		if pixel < count - width {
			next[3] = Some(pixel + width);
		}
		for to in next.into_iter().flatten() {
			if mask[to] != 0 || !allowed(to) {
				continue;
			}
			let o = to * 4;
			let from = [data[pixel * 4] as f64, data[pixel * 4 + 1] as f64, data[pixel * 4 + 2] as f64];
			let joins = data[o + 3] == 0 || (squared_distance(data, o, from) <= local_sq && nearest_seed_squared(data, o, &seeds) <= global_sq);
			if joins {
				mask[to] = 1;
				queue.push(to);
			}
		}
	}
	mask
}

/// paintMask(paint, size, { x, y, radius, value }): fills a disc of the layer with `value`; answers the cells changed.
pub fn paint_mask<T: Copy + PartialEq>(paint: &mut [T], width: usize, height: usize, x: f64, y: f64, radius: f64, value: T) -> usize {
	let (cx, cy) = (round(x), round(y));
	let r = 0.5f64.max(radius);
	let reach = r.floor();
	let mut changed = 0;
	if !(cx.is_finite() && cy.is_finite()) || width == 0 || height == 0 {
		return 0;
	}
	let (row0, row1) = (0f64.max(cy - reach), (height as f64 - 1.0).min(cy + reach));
	let (col0, col1) = (0f64.max(cx - reach), (width as f64 - 1.0).min(cx + reach));
	let mut row = row0;
	while row <= row1 {
		let mut column = col0;
		while column <= col1 {
			if (column - cx).powi(2) + (row - cy).powi(2) <= r * r {
				let cell = row as usize * width + column as usize;
				if paint[cell] != value {
					paint[cell] = value;
					changed += 1;
				}
			}
			column += 1.0;
		}
		row += 1.0;
	}
	changed
}

/// combineMask(auto, paint, { width, height, paintWidth, paintHeight }): a copy of `auto` with the (possibly coarser)
/// paint layer laid over it.
pub fn combine_mask(auto: &[u8], paint: Option<&[i8]>, width: usize, height: usize, paint_width: usize, paint_height: usize) -> Vec<u8> {
	let mut out = auto.to_vec();
	let Some(paint) = paint else { return out };
	for y in 0..height {
		let paint_row = (paint_height.saturating_sub(1)).min(y * paint_height / height) * paint_width;
		for x in 0..width {
			let cell = paint.get(paint_row + (paint_width.saturating_sub(1)).min(x * paint_width / width)).copied().unwrap_or(0);
			if cell > 0 {
				out[y * width + x] = 1;
			} else if cell < 0 {
				out[y * width + x] = 0;
			}
		}
	}
	out
}

const AXES: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// One pass of rim trim: a kept pixel facing the background on one side goes when three kept pixels back it up on the
/// other side.
fn trim_rim(mask: &[u8], width: usize, height: usize) -> Vec<u8> {
	let mut out = mask.to_vec();
	let (w, h) = (width as i64, height as i64);
	let kept = |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h && mask[(y * w + x) as usize] == 0;
	for y in 0..h {
		for x in 0..w {
			if !kept(x, y) {
				continue;
			}
			for (dx, dy) in AXES {
				if kept(x - dx, y - dy) {
					continue;
				}
				if kept(x + dx, y + dy) && kept(x + 2 * dx, y + 2 * dy) && kept(x + 3 * dx, y + 3 * dy) {
					out[(y * w + x) as usize] = 1;
					break;
				}
			}
		}
	}
	out
}

fn feather_alpha(alpha: &[f64], width: usize, height: usize) -> Vec<f64> {
	let mut out = vec![0.0; alpha.len()];
	for y in 0..height {
		for x in 0..width {
			let p = y * width + x;
			let mut sum = alpha[p];
			let mut n = 1.0;
			if x > 0 {
				sum += alpha[p - 1];
				n += 1.0;
			}
			if x < width - 1 {
				sum += alpha[p + 1];
				n += 1.0;
			}
			if y > 0 {
				sum += alpha[p - width];
				n += 1.0;
			}
			if y < height - 1 {
				sum += alpha[p + width];
				n += 1.0;
			}
			let mean = sum / n;
			out[p] = if mean == alpha[p] { alpha[p] } else { mean };
		}
	}
	out
}

/// Clears small opaque groups that touch the frame edge; answers how many pixels it cleared.
fn clear_edge_specks(data: &mut [u8], width: usize, height: usize) -> usize {
	let count = width * height;
	let mut seen = vec![false; count];
	let limit = count as f64 * EDGE_SPECK_SHARE;
	let mut cleared = 0;
	let mut stack = Vec::new();
	let mut group = Vec::new();
	for start in border_offsets(width, height, 1).into_iter().map(|o| o >> 2) {
		if seen[start] || data[start * 4 + 3] < OPAQUE_ALPHA {
			continue;
		}
		seen[start] = true;
		stack.push(start);
		group.clear();
		while let Some(pixel) = stack.pop() {
			group.push(pixel);
			let x = pixel % width;
			let mut next = [None; 4];
			if x > 0 {
				next[0] = Some(pixel - 1);
			}
			if x < width - 1 {
				next[1] = Some(pixel + 1);
			}
			if pixel >= width {
				next[2] = Some(pixel - width);
			}
			if pixel < count - width {
				next[3] = Some(pixel + width);
			}
			for n in next.into_iter().flatten() {
				if seen[n] || data[n * 4 + 3] < OPAQUE_ALPHA {
					continue;
				}
				seen[n] = true;
				stack.push(n);
			}
		}
		if group.len() as f64 >= limit {
			continue;
		}
		for &p in &group {
			data[p * 4 + 3] = 0;
		}
		cleared += group.len();
	}
	cleared
}

/// applyMask(pixels, mask, { shrink, feather }): a copy of the picture with the mask applied (rim trim, alpha,
/// feather, edge clean-up) and how many pixels it removed.
pub fn apply_mask(data: &[u8], width: usize, height: usize, mask: &[u8], shrink: f64, feather: f64) -> (Vec<u8>, usize) {
	let mut out = data.to_vec();
	let count = width * height;
	if count == 0 {
		return (out, 0);
	}
	let mut trimmed = mask.to_vec();
	for _ in 0..(round(shrink).max(0.0) as usize) {
		trimmed = trim_rim(&trimmed, width, height);
	}
	let mut alpha = vec![0.0; count];
	let mut removed = 0;
	for p in 0..count {
		if trimmed.get(p).is_some_and(|c| *c != 0) {
			removed += 1;
		} else {
			alpha[p] = out[p * 4 + 3] as f64;
		}
	}
	for _ in 0..(round(feather).max(0.0) as usize) {
		alpha = feather_alpha(&alpha, width, height);
	}
	for p in 0..count {
		out[p * 4 + 3] = clamp_u8(round(alpha[p]));
	}
	removed += clear_edge_specks(&mut out, width, height);
	(out, removed)
}

/// opaqueBounds(pixels, threshold): the tightest box (x, y, width, height) around pixels at least `threshold` opaque.
pub fn opaque_bounds(data: &[u8], width: usize, height: usize, threshold: u8) -> Option<(usize, usize, usize, usize)> {
	let (mut left, mut top, mut right, mut bottom) = (width, height, None::<usize>, 0);
	for y in 0..height {
		for x in 0..width {
			if data[(y * width + x) * 4 + 3] < threshold {
				continue;
			}
			left = left.min(x);
			right = Some(right.map_or(x, |r| r.max(x)));
			top = top.min(y);
			bottom = y;
		}
	}
	right.map(|r| (left, top, r - left + 1, bottom - top + 1))
}

/// cropPixels(pixels, box): the box's rows copied out.
pub fn crop_pixels(data: &[u8], width: usize, b: (usize, usize, usize, usize)) -> Vec<u8> {
	let (bx, by, bw, bh) = b;
	let mut out = Vec::with_capacity(bw * bh * 4);
	for row in 0..bh {
		let from = ((by + row) * width + bx) * 4;
		out.extend_from_slice(&data[from..from + bw * 4]);
	}
	out
}

/// What cutOutBackground asks of the picture: grow (or take) the mask, lay the paint over it, apply it, trim to the
/// box unless `trim` is false. Answers the result's RGBA, size, its height over the source's, and the removed share.
#[derive(Debug)]
pub struct Cut {
	pub data: Vec<u8>,
	pub width: usize,
	pub height: usize,
	pub height_scale: f64,
	pub removed: f64,
}

#[derive(Clone)]
pub struct CutAsk<'a> {
	pub mask: Option<&'a [u8]>,
	pub paint: Option<&'a [i8]>,
	pub paint_width: usize,
	pub paint_height: usize,
	pub points: Option<Vec<(f64, f64)>>,
	pub tolerance: f64,
	pub shrink: f64,
	pub feather: f64,
	pub trim: bool,
}

pub fn cut_out(data: &[u8], width: usize, height: usize, ask: &CutAsk) -> Result<Cut, String> {
	if ask.mask.is_some_and(|m| m.len() != width * height) {
		return Err("That mask was made for a different picture.".into());
	}
	let grown = match ask.mask {
		Some(m) => m.to_vec(),
		None => background_mask(data, width, height, ask.points.as_deref(), ask.tolerance, None),
	};
	let combined = combine_mask(&grown, ask.paint, width, height, ask.paint_width, ask.paint_height);
	let (applied, removed) = apply_mask(data, width, height, &combined, ask.shrink, ask.feather);
	let b = opaque_bounds(&applied, width, height, OPAQUE_ALPHA).ok_or("That removed the whole picture; try a lower tolerance.")?;
	let (out, w, h) = if ask.trim { (crop_pixels(&applied, width, b), b.2, b.3) } else { (applied, width, height) };
	Ok(Cut {
		data: out,
		width: w,
		height: h,
		height_scale: if height > 0 { h as f64 / height as f64 } else { 1.0 },
		removed: removed as f64 / (width * height) as f64,
	})
}

/// encodeMask's picture of a mask: white for background, black for keep, opaque.
pub fn mask_rgba(mask: &[u8], width: usize, height: usize) -> Vec<u8> {
	let mut out = vec![0u8; width * height * 4];
	for p in 0..width * height {
		let shade = if mask.get(p).is_some_and(|c| *c != 0) { 255 } else { 0 };
		out[p * 4..p * 4 + 4].copy_from_slice(&[shade, shade, shade, 255]);
	}
	out
}

/// decodeMask's mask of a picture: red over 127 is background.
pub fn mask_of_rgba(rgba: &[u8]) -> Vec<u8> {
	rgba.chunks_exact(4).map(|px| u8::from(px[0] > 127)).collect()
}

/// One loaded picture of the matte editor: the full picture, the preview's base colours and the full-resolution cell
/// each preview pixel stands for, the layer (1 marked for removal), its history and the stroke under way.
pub struct Editor {
	full: Vec<u8>,
	width: usize,
	height: usize,
	base: Vec<u8>,
	cells: Vec<usize>,
	layer: Vec<u8>,
	painted: i64,
	history: Vec<Vec<u8>>,
	step: usize,
	stroke: Option<Stroke>,
}

struct Stroke {
	value: u8,
	before: Vec<u8>,
	seeds: Vec<(f64, f64)>,
}

impl Editor {
	/// load(asset) after the decode: buildBase(preview, full), an empty layer, one history entry.
	pub fn open(full: Vec<u8>, width: usize, height: usize, preview: &[u8], pw: usize, ph: usize) -> Editor {
		let count = pw * ph;
		let mut base = vec![0u8; count * 3];
		let mut cells = vec![0usize; count];
		let (sx, sy) = (width as f64 / pw as f64, height as f64 / ph as f64);
		for y in 0..ph {
			let fy = (height - 1).min((y as f64 * sy).floor() as usize);
			for x in 0..pw {
				let i = y * pw + x;
				let alpha = preview[i * 4 + 3] as f64 / 255.0;
				for c in 0..3 {
					base[i * 3 + c] = clamp_u8(preview[i * 4 + c] as f64 * alpha + UNDERLAY[c] * (1.0 - alpha));
				}
				cells[i] = fy * width + (width - 1).min((x as f64 * sx).floor() as usize);
			}
		}
		let layer = vec![0u8; width * height];
		Editor { full, width, height, base, cells, history: vec![layer.clone()], layer, painted: 0, step: 0, stroke: None }
	}

	fn count_marked(&self) -> i64 {
		self.layer.iter().map(|c| *c as i64).sum()
	}

	fn push_history(&mut self) {
		self.history.truncate(self.step + 1);
		self.history.push(self.layer.clone());
		while self.history.len() > MATTE_HISTORY + 1 {
			self.history.remove(0);
		}
		self.step = self.history.len() - 1;
	}

	/// The preview as drawn: base colours, marked cells under the violet; RGBA rows top first.
	pub fn view(&self) -> Vec<u8> {
		let mut out = vec![0u8; self.cells.len() * 4];
		for (i, &cell) in self.cells.iter().enumerate() {
			let marked = self.layer[cell] != 0;
			for c in 0..3 {
				let colour = self.base[i * 3 + c] as f64;
				out[i * 4 + c] = if marked { clamp_u8(colour * PICTURE_SHARE + MATTE_PURPLE[c] * (1.0 - PICTURE_SHARE)) } else { colour as u8 };
			}
			out[i * 4 + 3] = 255;
		}
		out
	}

	pub fn layer(&self) -> &[u8] {
		&self.layer
	}

	pub fn painted(&self) -> i64 {
		self.painted
	}

	pub fn can_undo(&self) -> bool {
		self.step > 0
	}

	pub fn can_redo(&self) -> bool {
		self.step + 1 < self.history.len()
	}

	pub fn begin_stroke(&mut self, value: u8) {
		self.stroke = Some(Stroke { value, before: self.layer.clone(), seeds: Vec::new() });
	}

	/// dab(x, y): the stroke's disc at (x, y); answers the cells changed.
	pub fn dab(&mut self, x: f64, y: f64, radius: f64) -> usize {
		let Some(stroke) = self.stroke.as_mut() else { return 0 };
		stroke.seeds.push((x, y));
		let value = stroke.value;
		let changed = paint_mask(&mut self.layer, self.width, self.height, x, y, radius, value);
		self.painted += if value != 0 { changed as i64 } else { -(changed as i64) };
		changed
	}

	/// finishStroke(): grow from every touched point; an erase is fenced to what was marked before. Answers whether
	/// the layer changed (then a history entry is pushed).
	pub fn finish(&mut self, tolerance: f64) -> bool {
		let Some(stroke) = self.stroke.take() else { return false };
		let within = if stroke.value == 0 { Some(stroke.before.as_slice()) } else { None };
		let grown = background_mask(&self.full, self.width, self.height, Some(&stroke.seeds), tolerance, within);
		for (i, g) in grown.iter().enumerate() {
			if *g != 0 {
				self.layer[i] = stroke.value;
			}
		}
		if self.layer == stroke.before {
			return false;
		}
		self.painted = self.count_marked();
		self.push_history();
		true
	}

	/// setMask(mask, width, height): false for a mask of another size.
	pub fn set_mask(&mut self, mask: &[u8], width: usize, height: usize) -> bool {
		if width != self.width || height != self.height || mask.len() != self.layer.len() {
			return false;
		}
		for (l, m) in self.layer.iter_mut().zip(mask) {
			*l = u8::from(*m != 0);
		}
		self.painted = self.count_marked();
		self.push_history();
		true
	}

	/// autoDetect(tolerance): the grown background added to the layer; answers the cells added.
	pub fn auto_detect(&mut self, tolerance: f64) -> usize {
		let grown = background_mask(&self.full, self.width, self.height, None, tolerance, None);
		let mut added = 0;
		for (i, g) in grown.iter().enumerate() {
			if *g == 0 || self.layer[i] != 0 {
				continue;
			}
			self.layer[i] = 1;
			added += 1;
		}
		self.painted += added as i64;
		if added > 0 {
			self.push_history();
		}
		added
	}

	pub fn clear(&mut self) {
		self.layer.fill(0);
		self.painted = 0;
		self.push_history();
	}

	/// undo (by -1) or redo (by 1): answers whether it moved.
	pub fn step_by(&mut self, by: i64) -> bool {
		let ok = if by < 0 { self.can_undo() } else { self.can_redo() };
		if !ok {
			return false;
		}
		self.step = if by < 0 { self.step - 1 } else { self.step + 1 };
		self.layer.copy_from_slice(&self.history[self.step]);
		self.painted = self.count_marked();
		true
	}

	pub fn stats(&self) -> Value {
		Value::obj(vec![
			("painted", Value::Num(self.painted as f64)),
			("coverage", Value::Num(self.painted as f64 / (self.width * self.height) as f64)),
			("canUndo", Value::Bool(self.can_undo())),
			("canRedo", Value::Bool(self.can_redo())),
		])
	}
}

thread_local! {
	static EDITORS: RefCell<(u32, HashMap<u32, Editor>)> = RefCell::new((0, HashMap::new()));
}

/// Opens an editor over a decoded picture and its preview; answers its id.
pub fn open_editor(full: Vec<u8>, width: usize, height: usize, preview: &[u8], pw: usize, ph: usize) -> u32 {
	let editor = Editor::open(full, width, height, preview, pw, ph);
	EDITORS.with(|e| {
		let mut e = e.borrow_mut();
		e.0 += 1;
		let id = e.0;
		e.1.insert(id, editor);
		id
	})
}

pub fn close_editor(id: u32) {
	EDITORS.with(|e| {
		e.borrow_mut().1.remove(&id);
	});
}

/// `then` on editor `id`, or an error naming it.
pub fn with_editor<T>(id: u32, then: impl FnOnce(&mut Editor) -> T) -> Result<T, String> {
	EDITORS.with(|e| e.borrow_mut().1.get_mut(&id).map(then).ok_or_else(|| format!("no matte editor {id} is open")))
}

fn num(params: &Value, key: &str) -> f64 {
	params.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let id = num(params, "editor");
	if !id.is_finite() {
		return Err(format!("{method}: no editor named"));
	}
	let id = id as u32;
	match method {
		"matte.stroke" => with_editor(id, |e| {
			e.begin_stroke(u8::from(num(params, "value") != 0.0));
			Value::Null
		}),
		"matte.dab" => with_editor(id, |e| Value::Num(e.dab(num(params, "x"), num(params, "y"), num(params, "radius")) as f64)),
		"matte.finish" => with_editor(id, |e| Value::Bool(e.finish(num(params, "tolerance")))),
		"matte.auto" => with_editor(id, |e| Value::Num(e.auto_detect(num(params, "tolerance")) as f64)),
		"matte.clear" => with_editor(id, |e| {
			e.clear();
			Value::Null
		}),
		"matte.step" => with_editor(id, |e| Value::Bool(e.step_by(num(params, "by") as i64))),
		"matte.stats" => with_editor(id, |e| e.stats()),
		_ => Err(format!("unknown method {method}")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn picture(width: usize, height: usize, colour: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
		let mut d = vec![0u8; width * height * 4];
		for y in 0..height {
			for x in 0..width {
				d[(y * width + x) * 4..(y * width + x) * 4 + 4].copy_from_slice(&colour(x, y));
			}
		}
		d
	}
	fn in_box(x: usize, y: usize, x0: usize, y0: usize, x1: usize, y1: usize) -> bool {
		x >= x0 && x <= x1 && y >= y0 && y <= y1
	}
	fn alpha(d: &[u8], w: usize, x: usize, y: usize) -> u8 {
		d[(y * w + x) * 4 + 3]
	}
	const WALL: [u8; 4] = [190, 192, 188, 255];
	fn flat() -> Vec<u8> {
		picture(80, 120, |x, y| if in_box(x, y, 20, 30, 59, 89) { [200, 60, 50, 255] } else { WALL })
	}
	fn cut(d: &[u8], w: usize, h: usize, points: Option<&[(f64, f64)]>, tolerance: f64, shrink: f64, feather: f64) -> (Vec<u8>, usize) {
		let mask = background_mask(d, w, h, points, tolerance, None);
		apply_mask(d, w, h, &mask, shrink, feather)
	}

	#[test]
	fn clamped_stores_round_ties_to_even() {
		assert_eq!([clamp_u8(0.5), clamp_u8(1.5), clamp_u8(2.5), clamp_u8(2.6), clamp_u8(-3.0), clamp_u8(300.0), clamp_u8(f64::NAN)], [0, 2, 2, 3, 0, 255, 0]);
	}

	#[test]
	fn flat_wall_goes_exactly() {
		let f = flat();
		let (out, removed) = cut(&f, 80, 120, None, 0.18, 0.0, 0.0);
		assert_eq!(removed, 7200);
		for y in 0..120 {
			for x in 0..80 {
				assert_eq!(alpha(&out, 80, x, y) > 0, in_box(x, y, 20, 30, 59, 89));
			}
		}
		assert_eq!(opaque_bounds(&out, 80, 120, OPAQUE_ALPHA), Some((20, 30, 40, 60)));
		let cropped = crop_pixels(&out, 80, (20, 30, 40, 60));
		assert_eq!((cropped.len(), alpha(&cropped, 40, 0, 0)), (40 * 60 * 4, 255));
		assert_eq!(opaque_bounds(&picture(4, 4, |_, _| [0, 0, 0, 0]), 4, 4, OPAQUE_ALPHA), None);
	}

	#[test]
	fn graded_rooted_and_clicked() {
		let graded = picture(80, 120, |x, y| {
			if in_box(x, y, 20, 30, 59, 89) {
				return [40, 90, 190, 255];
			}
			let s = round(y as f64 / 119.0 * 80.0) as u8;
			[150 + s, 150 + s, 148 + s, 255]
		});
		let (g, _) = cut(&graded, 80, 120, None, 0.1, 0.0, 0.0);
		assert!([(5, 5), (5, 60), (5, 118)].iter().all(|&(x, y)| alpha(&g, 80, x, y) == 0) && alpha(&g, 80, 40, 60) == 255);
		let rooted = picture(80, 120, |x, y| if in_box(x, y, 30, 60, 49, 119) { [30, 140, 60, 255] } else { [205, 203, 200, 255] });
		let (r, _) = cut(&rooted, 80, 120, None, 0.18, 0.0, 0.0);
		assert_eq!([alpha(&r, 80, 40, 119), alpha(&r, 80, 40, 80), alpha(&r, 80, 5, 119), alpha(&r, 80, 70, 60)], [255, 255, 0, 0]);
		let two = picture(60, 60, |_, y| if y < 30 { [40, 40, 44, 255] } else { [220, 220, 216, 255] });
		let (c, _) = cut(&two, 60, 60, Some(&[(5.0, 50.0)]), 0.12, 0.0, 0.0);
		assert_eq!([alpha(&c, 60, 30, 50), alpha(&c, 60, 30, 5)], [0, 255]);
		assert_eq!(border_seeds(&two, 60, 60, Some(&[(5.0, 50.0)])).0.len(), 1);
	}

	#[test]
	fn shrink_and_feather() {
		let f = flat();
		let (s, _) = cut(&f, 80, 120, None, 0.18, 1.0, 0.0);
		assert_eq!([alpha(&s, 80, 20, 30), alpha(&s, 80, 22, 32)], [0, 255]);
		let (fe, _) = cut(&f, 80, 120, None, 0.18, 0.0, 1.0);
		let edge = alpha(&fe, 80, 20, 60);
		assert!(edge > 0 && edge < 255 && alpha(&fe, 80, 40, 60) == 255);
	}

	#[test]
	fn brush_combine_and_fence() {
		let f = flat();
		let at = |x: usize, y: usize| y * 80 + x;
		let mask = background_mask(&f, 80, 120, None, 0.18, None);
		assert!(mask[0] == 1 && mask[at(40, 60)] == 0);
		let mut paint = vec![0i8; 9600];
		let painted = paint_mask(&mut paint, 80, 120, 40.0, 60.0, 4.0, 1);
		assert!(painted > 40 && painted < 60 && paint[at(40, 60)] == 1 && paint[at(50, 60)] == 0);
		assert_eq!(paint_mask(&mut paint, 80, 120, 40.0, 60.0, 4.0, 1), 0);
		assert!(paint_mask(&mut paint, 80, 120, 0.0, 0.0, 3.0, 1) > 0 && paint[79] == 0);
		let combined = combine_mask(&mask, Some(&paint), 80, 120, 80, 120);
		assert_eq!(combined[at(40, 60)], 1);
		let mut keep = vec![0i8; 9600];
		paint_mask(&mut keep, 80, 120, 5.0, 5.0, 3.0, -1);
		assert_eq!(combine_mask(&mask, Some(&keep), 80, 120, 80, 120)[at(5, 5)], 0);
		assert_eq!(combine_mask(&mask, None, 80, 120, 80, 120)[0], 1);
		let mut coarse = vec![0i8; 40 * 60];
		paint_mask(&mut coarse, 40, 60, 20.0, 30.0, 3.0, 1);
		let scaled = combine_mask(&mask, Some(&coarse), 80, 120, 40, 60);
		assert_eq!([scaled[at(40, 60)], scaled[at(25, 35)]], [1, 0]);
		let set: usize = combined.iter().map(|c| *c as usize).sum();
		assert_eq!(apply_mask(&f, 80, 120, &combined, 0.0, 0.0).1, set);
		let fence: Vec<u8> = (0..9600).map(|i| u8::from(i < 60 * 80)).collect();
		let fenced = background_mask(&f, 80, 120, Some(&[(2.0, 2.0)]), 0.18, Some(&fence));
		assert_eq!([fenced[at(2, 2)], fenced[at(2, 30)], fenced[at(2, 80)]], [1, 1, 0]);
		assert!(background_mask(&f, 80, 120, Some(&[(2.0, 100.0)]), 0.18, Some(&fence)).iter().all(|c| *c == 0));
	}

	#[test]
	fn thin_teeth_and_rims() {
		const COMB: [u8; 4] = [60, 70, 120, 255];
		const CW: [u8; 4] = [200, 202, 198, 255];
		let teeth = [(20usize, 1usize), (30, 2), (45, 3), (60, 4), (75, 6), (95, 10)];
		let comb = picture(140, 80, |x, y| {
			if in_box(x, y, 10, 60, 129, 69) || ((20..=59).contains(&y) && teeth.iter().any(|&(s, w)| x >= s && x < s + w)) {
				COMB
			} else {
				CW
			}
		});
		let (c, _) = cut(&comb, 140, 80, None, 0.18, 1.0, 0.0);
		let survived: Vec<usize> = teeth.iter().map(|&(s, w)| (s..s + w).filter(|&x| alpha(&c, 140, x, 40) >= 128).count()).collect();
		assert_eq!(survived, vec![1, 2, 3, 2, 4, 8]);
		let blend = |share: f64| {
			let mut o = [255u8; 4];
			for k in 0..3 {
				o[k] = round(CW[k] as f64 + (COMB[k] as f64 - CW[k] as f64) * share) as u8;
			}
			o
		};
		let rimmed = picture(60, 40, |x, y| {
			if in_box(x, y, 20, 12, 39, 27) {
				COMB
			} else if in_box(x, y, 19, 11, 40, 28) {
				blend(0.5)
			} else if in_box(x, y, 18, 10, 41, 29) {
				blend(0.15)
			} else {
				CW
			}
		});
		let m = background_mask(&rimmed, 60, 40, None, 0.18, None);
		assert!(alpha(&apply_mask(&rimmed, 60, 40, &m, 0.0, 0.0).0, 60, 19, 20) > 0);
		let t = apply_mask(&rimmed, 60, 40, &m, 1.0, 0.0).0;
		assert_eq!([alpha(&t, 60, 19, 20), alpha(&t, 60, 20, 20)], [0, 255]);
	}

	#[test]
	fn cut_out_trims_and_refuses() {
		let f = flat();
		let ask = CutAsk { mask: None, paint: None, paint_width: 80, paint_height: 120, points: None, tolerance: 0.18, shrink: 0.0, feather: 0.0, trim: true };
		let c = cut_out(&f, 80, 120, &ask).unwrap();
		assert_eq!((c.width, c.height, c.height_scale, c.removed), (40, 60, 0.5, 0.75));
		let whole = cut_out(&f, 80, 120, &CutAsk { trim: false, ..ask.clone() }).unwrap();
		assert_eq!((whole.width, whole.height_scale), (80, 1.0));
		assert!(cut_out(&f, 80, 120, &CutAsk { tolerance: 1.5, ..ask.clone() }).unwrap_err().contains("lower tolerance"));
		assert!(cut_out(&f, 80, 120, &CutAsk { mask: Some(&[0; 4]), ..ask.clone() }).unwrap_err().contains("different picture"));
		let mask = background_mask(&f, 80, 120, None, 0.18, None);
		assert_eq!(mask_of_rgba(&mask_rgba(&mask, 80, 120)), mask);
	}

	#[test]
	fn editor_strokes_and_history() {
		let f = flat();
		let mut e = Editor::open(f.clone(), 80, 120, &f, 80, 120);
		assert!(!e.can_undo() && !e.can_redo());
		// a dab on the wall, then the stroke grows over the whole wall
		e.begin_stroke(1);
		assert!(e.dab(2.0, 2.0, 2.0) > 0);
		assert!(e.finish(0.18));
		assert_eq!(e.painted(), 7200);
		let view = e.view();
		assert_eq!(view[0..4], [clamp_u8(190.0 * 0.38 + 139.0 * 0.62), clamp_u8(192.0 * 0.38 + 92.0 * 0.62), clamp_u8(188.0 * 0.38 + 246.0 * 0.62), 255]);
		assert_eq!(view[(60 * 80 + 40) * 4..(60 * 80 + 40) * 4 + 3], [200, 60, 50]);
		// an erase is fenced to what was marked before it: the subject stays unmarked
		e.begin_stroke(0);
		e.dab(2.0, 2.0, 2.0);
		assert!(e.finish(0.18));
		assert_eq!(e.painted(), 0);
		assert!(e.step_by(-1) && e.painted() == 7200 && e.can_redo());
		assert!(e.step_by(1) && e.painted() == 0);
		assert_eq!(e.auto_detect(0.18), 7200);
		for _ in 0..10 {
			e.clear();
		}
		let mut undone = 0;
		while e.step_by(-1) {
			undone += 1;
		}
		assert_eq!(undone, MATTE_HISTORY);
		assert!(!e.set_mask(&[1; 4], 2, 2));
	}
}
