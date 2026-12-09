//! The few 2D canvas calls the plan diagram makes (plan_diagram.rs), drawn on the CPU into an RGBA picture: fill and
//! stroke of polygons, circles and lines, a dash pattern, and text set in the bundled typeface (cc-gpu text.rs).
//!
//! Every shape becomes closed polygons whose covered share of each pixel is measured by the non-zero rule (exact
//! along a row, `SUB_ROWS` rows per pixel), then blended source-over in 8 bits, as an antialiased canvas does. A
//! stroke is the union of its parts, each wound the same way: a convex polygon's outline is the ring between its
//! outer and inner offsets with mitred corners (the canvas's default join, limit 10), a line is a rectangle with butt
//! ends, a circle's outline the ring between two circles. A text's outline stroke (`strokeText`, the labels' halo)
//! is the band within half its width of the glyph sides, each pixel covered by its centre's distance (round joins).
//!
//! Changed from the page (THE POLICY: a browser's fonts): text is set in the bundled typeface's outlines (Helvetiker
//! bold), not the system font's, each character on the system font's advance and capital height (`PAGE_ADVANCE`);
//! a character the typeface lacks draws as its `?` glyph, the ellipsis as three dots.
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_gpu::text::glyph_edges;

pub type P = [f64; 2];
type Edge = (P, P);

/// Sample rows per pixel row.
const SUB_ROWS: usize = 16;
/// The canvas's default miter limit.
const MITER_LIMIT: f64 = 10.0;

/// The page font (`500 13px system-ui` in the Studio's browser on a Mac) at 13 px, as an earlier attempt at this lane
/// read it there (not read again; another machine's browser sets another font): each printable ASCII
/// character's advance, the ellipsis's, a wide (CJK, Hangul) and any other character's, the font box's ascent and
/// descent and the capital height. The bundled typeface's capital height per em (its "H" reaches 1013 of 1000).
const PAGE_EM_PX: f64 = 13.0;
const PAGE_ADVANCE: [f64; 95] = [
	3.4785, 4.1641, 6.5254, 8.29, 8.29, 12.4287, 9.3184, 4.0054, 5.0908, 5.0908, 6.1128, 8.29, 4.0054, 6.1128, 4.0054, 4.0117, 8.3472, 6.1636, 7.9409, 8.2583, 8.4805, 8.1567, 8.4043, 7.4775, 8.4678, 8.4043, 4.0054, 4.0054, 8.29, 8.29, 8.29, 6.7793, 11.8955, 8.9375, 8.6265, 9.3374, 9.458, 7.7822, 7.4712, 9.6865, 9.75, 3.6245, 7.1919, 8.709, 7.4204, 11.4258, 9.6865, 10.0166, 8.3472, 10.0166, 8.5947, 8.3726, 8.2773, 9.6104, 8.8867, 12.6826, 8.9692, 8.6709, 8.5884, 5.0908, 4.0117, 5.0908, 8.29, 7.6997, 6.4238, 7.2617, 8.0679, 7.3188, 8.0679, 7.4775, 4.8306, 8.0044, 7.7632, 3.3071, 3.3071, 7.2363, 3.396, 11.502, 7.6997, 7.7314, 8.0171, 8.0107, 5.1099, 6.9126, 4.8623, 7.6997, 7.1475, 10.3086, 6.9824, 7.2173, 7.0522, 5.0908, 3.4658, 5.0908, 8.29,
];
const PAGE_ELLIPSIS: f64 = 11.0322;
const PAGE_WIDE: f64 = 11.245;
const PAGE_OTHER: f64 = 8.29;
const PAGE_ASCENT: f64 = 13.0;
const PAGE_DESCENT: f64 = 3.0;
const PAGE_CAP: f64 = 9.1597;
const TYPEFACE_CAP_PER_EM: f64 = 1.013;

/// A colour and its alpha (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
	pub rgb: [f64; 3],
	pub alpha: f64,
}

/// `#rgb`, `#rrggbb` or `rgba(r, g, b, a)` (the forms the diagram uses); black when not one of them.
pub fn paint(css: &str) -> Paint {
	let s = css.trim();
	if let Some(hex) = s.strip_prefix('#').filter(|h| h.len() == 3 && h.is_ascii()) {
		let c = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).unwrap_or(0) as f64 * 17.0;
		return Paint { rgb: [c(0), c(1), c(2)], alpha: 1.0 };
	}
	if let Some(hex) = s.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii()) {
		let c = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) as f64;
		return Paint { rgb: [c(0), c(2), c(4)], alpha: 1.0 };
	}
	if let Some(body) = s.strip_prefix("rgba(").and_then(|b| b.strip_suffix(')')) {
		let n: Vec<f64> = body.split(',').map(|v| v.trim().parse::<f64>().unwrap_or(0.0)).collect();
		if n.len() == 4 {
			return Paint { rgb: [n[0], n[1], n[2]], alpha: n[3].clamp(0.0, 1.0) };
		}
	}
	Paint { rgb: [0.0; 3], alpha: 1.0 }
}

/// Text alignment about the pen's x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
	Left,
	Center,
	Right,
}

impl Align {
	/// `textAlign`'s word.
	pub fn word(self) -> &'static str {
		match self {
			Align::Left => "left",
			Align::Center => "center",
			Align::Right => "right",
		}
	}
}

/// A paint as the log keeps it: `[r, g, b, alpha]`.
fn style(p: Paint) -> Value {
	Value::Arr(vec![Value::Num(p.rgb[0]), Value::Num(p.rgb[1]), Value::Num(p.rgb[2]), Value::Num(p.alpha)])
}
fn nums(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|n| Value::Num(*n)).collect())
}
/// A sub-path of points as the log keeps it.
fn sub_path(pts: &[P], closed: bool) -> Value {
	Value::obj(vec![("pts", Value::Arr(pts.iter().map(|p| nums(p)).collect())), ("closed", Value::Bool(closed))])
}
/// A whole circle (`arc(x, y, r, 0, 2 PI)`) as the log keeps it.
fn arc(c: P, r: f64) -> Value {
	Value::obj(vec![("arc", nums(&[c[0], c[1], r]))])
}

/// An opaque picture, rows top first, RGBA8.
pub struct Canvas {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
	/// the em of the text in pixels
	pub font_px: f64,
	/// When kept: every call as the page's 2D context received it (the measure's records drawn), one JSON object a
	/// call: `fill`, `stroke` (with its path), `text`, `halo` (the text's outline stroke), `fillRect`, `strokeRect`.
	pub log: Option<Vec<Value>>,
	/// Each character's outline at the pen's origin and the typeface's own advance, read once from the typeface.
	glyph_cache: std::cell::RefCell<std::collections::HashMap<char, (Vec<Edge>, f64)>>,
}

fn signed_area(poly: &[P]) -> f64 {
	let mut a = 0.0;
	for i in 0..poly.len() {
		let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
		a += p[0] * q[1] - q[0] * p[1];
	}
	a / 2.0
}

/// The polygon wound counter-clockwise in canvas pixels (a positive signed area), so unions add up.
fn positive(mut poly: Vec<P>) -> Vec<P> {
	if signed_area(&poly) < 0.0 {
		poly.reverse();
	}
	poly
}

fn edges_of(polys: &[Vec<P>]) -> Vec<Edge> {
	let mut out = Vec::new();
	for poly in polys {
		for i in 0..poly.len() {
			out.push((poly[i], poly[(i + 1) % poly.len()]));
		}
	}
	out
}

/// A circle as a polygon, counter-clockwise when `ccw`.
pub fn circle(c: P, r: f64, ccw: bool) -> Vec<P> {
	let n = ((2.0 * m::PI * r / 0.5).ceil() as usize).clamp(24, 512);
	let mut out: Vec<P> = (0..n).map(|i| {
		let a = 2.0 * m::PI * i as f64 / n as f64;
		[c[0] + r * m::cos(a), c[1] + r * m::sin(a)]
	}).collect();
	if signed_area(&out) < 0.0 && ccw || signed_area(&out) > 0.0 && !ccw {
		out.reverse();
	}
	out
}

/// The rectangle a line `a -> b` of `width` covers (butt ends).
fn segment(a: P, b: P, width: f64) -> Option<Vec<P>> {
	let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
	let len = (dx * dx + dy * dy).sqrt();
	if !(len > 1e-12) || !a.iter().chain(b.iter()).all(|v| v.is_finite()) {
		return None;
	}
	let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
	Some(positive(vec![[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]]))
}

/// The convex polygon `poly` (positive) moved out by `d` (in by a negative `d`) along its edges' normals, corners
/// mitred, a corner past the miter limit bevelled (outward only).
fn offset(poly: &[P], d: f64) -> Vec<P> {
	let n = poly.len();
	let normal = |i: usize| {
		let (a, b) = (poly[i], poly[(i + 1) % n]);
		let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
		let len = (dx * dx + dy * dy).sqrt().max(1e-300);
		// outward for a positive (counter-clockwise in y-down pixels: clockwise on screen) polygon
		[dy / len, -dx / len]
	};
	let mut out = Vec::new();
	for i in 0..n {
		let (n0, n1) = (normal((i + n - 1) % n), normal(i));
		let p = poly[i];
		let cos = (n0[0] * n1[0] + n0[1] * n1[1]).clamp(-1.0, 1.0);
		let half = ((1.0 + cos) / 2.0).sqrt();
		if d > 0.0 && (half < 1e-9 || 1.0 / half > MITER_LIMIT) {
			out.push([p[0] + n0[0] * d, p[1] + n0[1] * d]);
			out.push([p[0] + n1[0] * d, p[1] + n1[1] * d]);
			continue;
		}
		let (bx, by) = (n0[0] + n1[0], n0[1] + n1[1]);
		let bl = (bx * bx + by * by).sqrt();
		if bl < 1e-12 {
			out.push([p[0] + n1[0] * d, p[1] + n1[1] * d]);
			continue;
		}
		let k = d / half;
		out.push([p[0] + bx / bl * k, p[1] + by / bl * k]);
	}
	out
}

fn convex(poly: &[P]) -> bool {
	let n = poly.len();
	if n < 3 {
		return false;
	}
	let mut sign = 0.0;
	for i in 0..n {
		let (a, b, c) = (poly[i], poly[(i + 1) % n], poly[(i + 2) % n]);
		let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
		if cross.abs() < 1e-12 {
			continue;
		}
		if sign == 0.0 {
			sign = cross.signum();
		} else if cross.signum() != sign {
			return false;
		}
	}
	true
}

impl Canvas {
	pub fn new(width: u32, height: u32, background: &str) -> Canvas {
		let p = paint(background);
		let px = [p.rgb[0] as u8, p.rgb[1] as u8, p.rgb[2] as u8, 255];
		let mut rgba = vec![0u8; (width * height * 4) as usize];
		for c in rgba.chunks_exact_mut(4) {
			c.copy_from_slice(&px);
		}
		Canvas { width, height, rgba, font_px: 13.0, log: None, glyph_cache: Default::default() }
	}

	/// Blends `paint` over the pixels the non-zero rule finds inside `edges`.
	fn fill_edges(&mut self, edges: &[Edge], paint: Paint) {
		if edges.is_empty() || paint.alpha <= 0.0 {
			return;
		}
		let (w, h) = (self.width as f64, self.height as f64);
		let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
		for (a, b) in edges {
			for p in [a, b] {
				if !p[0].is_finite() || !p[1].is_finite() {
					return;
				}
				x0 = x0.min(p[0]);
				x1 = x1.max(p[0]);
				y0 = y0.min(p[1]);
				y1 = y1.max(p[1]);
			}
		}
		let (cx0, cx1) = (x0.floor().max(0.0) as usize, (x1.ceil().min(w)).max(0.0) as usize);
		let (cy0, cy1) = (y0.floor().max(0.0) as usize, (y1.ceil().min(h)).max(0.0) as usize);
		if cx1 <= cx0 || cy1 <= cy0 {
			return;
		}
		let span = cx1 - cx0;
		let mut row = vec![0f64; span];
		let mut full = vec![0f64; span + 1];
		let step = 1.0 / SUB_ROWS as f64;
		let mut xs: Vec<(f64, i32)> = Vec::new();
		// the edges that reach into each pixel row
		let mut rows: Vec<Vec<usize>> = vec![Vec::new(); cy1 - cy0];
		for (i, (a, b)) in edges.iter().enumerate() {
			let (lo, hi) = (a[1].min(b[1]), a[1].max(b[1]));
			if hi <= cy0 as f64 || lo >= cy1 as f64 || lo == hi {
				continue;
			}
			let (r0, r1) = ((lo.floor().max(cy0 as f64)) as usize, (hi.ceil().min(cy1 as f64)) as usize);
			for r in r0..r1 {
				rows[r - cy0].push(i);
			}
		}
		// each channel's result over each 8-bit value under a whole pixel of `paint`
		let whole: [[u8; 256]; 3] = std::array::from_fn(|k| std::array::from_fn(|d| (paint.rgb[k] * paint.alpha + d as f64 * (1.0 - paint.alpha)).round().clamp(0.0, 255.0) as u8));
		for y in cy0..cy1 {
			let near = &rows[y - cy0];
			if near.is_empty() {
				continue;
			}
			row.iter_mut().for_each(|c| *c = 0.0);
			let mut any = false;
			for k in 0..SUB_ROWS {
				let sy = y as f64 + (k as f64 + 0.5) * step;
				xs.clear();
				xs.extend(near.iter().map(|&i| &edges[i]).filter(|(a, b)| (a[1] > sy) != (b[1] > sy)).map(|(a, b)| (a[0] + (sy - a[1]) * (b[0] - a[0]) / (b[1] - a[1]), if b[1] > a[1] { 1 } else { -1 })));
				if xs.is_empty() {
					continue;
				}
				xs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
				let mut wind = 0;
				for i in 0..xs.len() {
					wind += xs[i].1;
					if wind == 0 || i + 1 >= xs.len() {
						continue;
					}
					let (l, r) = (xs[i].0.max(cx0 as f64), xs[i + 1].0.min(cx1 as f64));
					if r <= l {
						continue;
					}
					any = true;
					// the pixels the span ends in take their share; the whole ones between take `step` through `full`
					let (fl, fr) = (l.floor() as usize, r.floor() as usize);
					if fl == fr {
						row[fl - cx0] += (r - l) * step;
					} else {
						row[fl - cx0] += (fl as f64 + 1.0 - l) * step;
						if fr < cx1 {
							row[fr - cx0] += (r - fr as f64) * step;
						}
						full[fl + 1 - cx0] += step;
						full[fr - cx0] -= step;
					}
				}
			}
			if !any {
				continue;
			}
			let mut run = 0.0;
			for i in 0..span {
				run += full[i];
				full[i] = 0.0;
				row[i] += run;
			}
			full[span] = 0.0;
			for (i, c) in row.iter().enumerate() {
				let c = c.clamp(0.0, 1.0);
				if c <= 0.0 || paint.alpha <= 0.0 {
					continue;
				}
				let at = ((y * self.width as usize) + cx0 + i) * 4;
				if c >= 1.0 {
					// a whole pixel: the same sum, looked up
					for k in 0..3 {
						self.rgba[at + k] = whole[k][self.rgba[at + k] as usize];
					}
					continue;
				}
				let a = c * paint.alpha;
				for k in 0..3 {
					let d = self.rgba[at + k] as f64;
					self.rgba[at + k] = (paint.rgb[k] * a + d * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
				}
			}
		}
	}

	fn record(&mut self, op: &str, fields: Vec<(&str, Value)>) {
		if let Some(log) = self.log.as_mut() {
			let mut all = vec![("op", Value::str(op))];
			all.extend(fields);
			log.push(Value::obj(all));
		}
	}

	/// The private fill every call ends in (not recorded).
	fn fill_polys(&mut self, polys: &[Vec<P>], paint: Paint) {
		self.fill_edges(&edges_of(polys), paint);
	}

	/// `fill()` of closed polygons.
	pub fn fill(&mut self, polys: &[Vec<P>], paint: Paint) {
		self.record("fill", vec![("style", style(paint)), ("path", Value::Arr(polys.iter().map(|p| sub_path(p, true)).collect()))]);
		self.fill_polys(polys, paint);
	}

	/// `fillRect`.
	pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64, paint: Paint) {
		self.record("fillRect", vec![("r", nums(&[x, y, w, h])), ("style", style(paint))]);
		self.fill_polys(&[vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]], paint);
	}

	/// `stroke()` of a closed polygon: a convex one as the ring of its mitred offsets, any other as its sides.
	pub fn stroke_closed(&mut self, poly: &[P], width: f64, paint: Paint) {
		self.record("stroke", vec![("style", style(paint)), ("lw", Value::Num(width)), ("dash", Value::Arr(vec![])), ("path", Value::Arr(vec![sub_path(poly, true)]))]);
		self.stroke_polys(poly, width, paint);
	}

	fn stroke_polys(&mut self, poly: &[P], width: f64, paint: Paint) {
		let pts: Vec<P> = poly.iter().copied().fold(Vec::new(), |mut v, p| {
			if v.last() != Some(&p) {
				v.push(p);
			}
			v
		});
		let mut pts = pts;
		while pts.len() > 1 && pts.first() == pts.last() {
			pts.pop();
		}
		if pts.len() < 2 {
			return;
		}
		if pts.len() >= 3 && convex(&pts) && signed_area(&pts).abs() > 1e-12 {
			let poly = positive(pts);
			let outer = offset(&poly, width / 2.0);
			let inner = offset(&poly, -width / 2.0);
			let mut polys = vec![outer];
			// a hole only while the inner offset still runs the same way as the polygon (it has not collapsed)
			let same_way = inner.len() == poly.len() && signed_area(&inner) > 0.0 && (0..poly.len()).all(|i| {
				let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
				let (c, d) = (inner[i], inner[(i + 1) % inner.len()]);
				(b[0] - a[0]) * (d[0] - c[0]) + (b[1] - a[1]) * (d[1] - c[1]) > 0.0
			});
			if same_way {
				let mut hole = inner;
				hole.reverse();
				polys.push(hole);
			}
			self.fill_polys(&polys, paint);
			return;
		}
		let mut polys = Vec::new();
		for i in 0..pts.len() {
			if let Some(s) = segment(pts[i], pts[(i + 1) % pts.len()], width) {
				polys.push(s);
			}
		}
		self.fill_polys(&polys, paint);
	}

	/// `strokeRect`.
	pub fn stroke_rect(&mut self, x: f64, y: f64, w: f64, h: f64, width: f64, paint: Paint) {
		self.record("strokeRect", vec![("r", nums(&[x, y, w, h])), ("lw", Value::Num(width)), ("style", style(paint))]);
		self.stroke_polys(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], width, paint);
	}

	/// `moveTo(a); lineTo(b); stroke()`, with `dash` (`setLineDash`) when not empty.
	pub fn line(&mut self, a: P, b: P, width: f64, paint: Paint, dash: &[f64]) {
		self.record("stroke", vec![("style", style(paint)), ("lw", Value::Num(width)), ("dash", nums(dash)), ("path", Value::Arr(vec![sub_path(&[a, b], false)]))]);
		let mut polys = Vec::new();
		if dash.is_empty() || dash.iter().sum::<f64>() <= 0.0 {
			polys.extend(segment(a, b, width));
		} else {
			let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
			let len = (dx * dx + dy * dy).sqrt();
			let (mut at, mut i) = (0.0, 0usize);
			while at < len {
				let d = dash[i % dash.len()];
				if i % 2 == 0 {
					let (s, e) = (at, (at + d).min(len));
					let p = |t: f64| [a[0] + dx * t / len, a[1] + dy * t / len];
					polys.extend(segment(p(s), p(e), width));
				}
				at += d;
				i += 1;
			}
		}
		self.fill_polys(&polys, paint);
	}

	/// `arc(c, r, 0, 2 PI); fill()`.
	pub fn fill_circle(&mut self, c: P, r: f64, paint: Paint) {
		self.record("fill", vec![("style", style(paint)), ("path", Value::Arr(vec![arc(c, r)]))]);
		if r > 0.0 {
			self.fill_polys(&[circle(c, r, true)], paint);
		}
	}

	/// `arc(c, r, 0, 2 PI); stroke()`.
	pub fn stroke_circle(&mut self, c: P, r: f64, width: f64, paint: Paint) {
		self.record("stroke", vec![("style", style(paint)), ("lw", Value::Num(width)), ("dash", Value::Arr(vec![])), ("path", Value::Arr(vec![arc(c, r)]))]);
		let inner = r - width / 2.0;
		let mut polys = vec![circle(c, r + width / 2.0, true)];
		if inner > 0.0 {
			polys.push(circle(c, inner, false));
		}
		self.fill_polys(&polys, paint);
	}

	/// The glyph outlines of `text` with `align` about `x` and the middle baseline at `y` (`textBaseline = "middle"`:
	/// halfway between the font box's ascent and descent). Each character takes the page font's advance and cap
	/// height; its outline is the bundled typeface's glyph (its `?` when it has none) stretched to that advance.
	fn glyphs(&self, text: &str, x: f64, y: f64, align: Align) -> Vec<Edge> {
		let k = self.font_px / PAGE_EM_PX;
		let advance = |c: char| -> f64 {
			let code = c as u32;
			k * if (32..=126).contains(&code) {
				PAGE_ADVANCE[(code - 32) as usize]
			} else if c == '\u{2026}' {
				PAGE_ELLIPSIS
			} else if (0x1100..=0x11ff).contains(&code) || (0x2e80..=0xa4cf).contains(&code) || (0xac00..=0xd7af).contains(&code) || (0xf900..=0xfaff).contains(&code) || (0xff00..=0xffef).contains(&code) {
				PAGE_WIDE
			} else {
				PAGE_OTHER
			}
		};
		let width: f64 = text.chars().map(advance).sum();
		let start = match align {
			Align::Left => x,
			Align::Center => x - width / 2.0,
			Align::Right => x - width,
		};
		let baseline = y + k * (PAGE_ASCENT - PAGE_DESCENT) / 2.0;
		// the bundled typeface's em at the page font's cap height
		let em = k * PAGE_CAP / TYPEFACE_CAP_PER_EM;
		let mut edges = Vec::new();
		let mut pen = start;
		let mut cache = self.glyph_cache.borrow_mut();
		for c in text.chars() {
			let a = advance(c);
			let (glyph, own) = cache.entry(c).or_insert_with(|| {
				let drawn: String = if c == '\u{2026}' { "...".into() } else { c.to_string() };
				let mut glyph = Vec::new();
				let own = glyph_edges(&drawn, em, 0.0, 0.0, &mut glyph);
				(glyph, own)
			});
			let sx = if *own > 0.0 { a / *own } else { 1.0 };
			edges.extend(glyph.iter().map(|(p, q)| ([pen + p[0] * sx, p[1] + baseline], [pen + q[0] * sx, q[1] + baseline])));
			pen += a;
		}
		edges
	}

	/// `fillText`.
	pub fn fill_text(&mut self, text: &str, x: f64, y: f64, align: Align, paint: Paint) {
		self.record("text", vec![("v", Value::str(text)), ("x", Value::Num(x)), ("y", Value::Num(y)), ("align", Value::str(align.word())), ("style", style(paint))]);
		let edges = self.glyphs(text, x, y, align);
		self.fill_edges(&edges, paint);
	}

	/// `strokeText` with `width`: the band within `width / 2` of the outline, each pixel covered by its centre's
	/// distance to the nearest outline side (`width / 2 + 0.5 - distance`, clamped to 0..1): round joins and ends.
	pub fn stroke_text(&mut self, text: &str, x: f64, y: f64, align: Align, width: f64, paint: Paint) {
		self.record("halo", vec![("v", Value::str(text)), ("x", Value::Num(x)), ("y", Value::Num(y)), ("align", Value::str(align.word())), ("lw", Value::Num(width)), ("style", style(paint))]);
		let edges = self.glyphs(text, x, y, align);
		self.band(&edges, width / 2.0, paint);
	}

	/// Blends `paint` over the pixels within `r` of any of `edges` (see `stroke_text`).
	fn band(&mut self, edges: &[Edge], r: f64, paint: Paint) {
		if edges.is_empty() || paint.alpha <= 0.0 || !(r > 0.0) {
			return;
		}
		let reach = r + 1.0;
		let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
		for (a, b) in edges {
			for p in [a, b] {
				if !p[0].is_finite() || !p[1].is_finite() {
					return;
				}
				x0 = x0.min(p[0]);
				x1 = x1.max(p[0]);
				y0 = y0.min(p[1]);
				y1 = y1.max(p[1]);
			}
		}
		let (w, h) = (self.width as f64, self.height as f64);
		let (bx0, bx1) = ((x0 - reach).floor().max(0.0) as usize, (x1 + reach).ceil().min(w).max(0.0) as usize);
		let (by0, by1) = ((y0 - reach).floor().max(0.0) as usize, (y1 + reach).ceil().min(h).max(0.0) as usize);
		if bx1 <= bx0 || by1 <= by0 {
			return;
		}
		let bw = bx1 - bx0;
		let mut cover = vec![0f64; bw * (by1 - by0)];
		for (a, b) in edges {
			let (ex0, ex1) = ((a[0].min(b[0]) - reach).floor().max(bx0 as f64) as usize, (a[0].max(b[0]) + reach).ceil().min(bx1 as f64) as usize);
			let (ey0, ey1) = ((a[1].min(b[1]) - reach).floor().max(by0 as f64) as usize, (a[1].max(b[1]) + reach).ceil().min(by1 as f64) as usize);
			let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
			let len2 = dx * dx + dy * dy;
			for py in ey0..ey1 {
				for px in ex0..ex1 {
					let (cx, cy) = (px as f64 + 0.5, py as f64 + 0.5);
					let t = if len2 > 0.0 { (((cx - a[0]) * dx + (cy - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
					let (qx, qy) = (a[0] + dx * t - cx, a[1] + dy * t - cy);
					let c = (r + 0.5 - (qx * qx + qy * qy).sqrt()).clamp(0.0, 1.0);
					let at = (py - by0) * bw + (px - bx0);
					if c > cover[at] {
						cover[at] = c;
					}
				}
			}
		}
		for (i, c) in cover.iter().enumerate() {
			let a = c * paint.alpha;
			if a <= 0.0 {
				continue;
			}
			let (px, py) = (bx0 + i % bw, by0 + i / bw);
			let at = (py * self.width as usize + px) * 4;
			for k in 0..3 {
				let d = self.rgba[at + k] as f64;
				self.rgba[at + k] = (paint.rgb[k] * a + d * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_ring_stroke_leaves_the_inside_and_a_fill_covers_it() {
		let mut c = Canvas::new(40, 40, "#ffffff");
		c.stroke_closed(&[[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]], 2.0, paint("#000000"));
		let at = |c: &Canvas, x: usize, y: usize| c.rgba[(y * 40 + x) * 4];
		assert_eq!(at(&c, 20, 20), 255);
		assert_eq!(at(&c, 10, 20), 0);
		assert_eq!(at(&c, 9, 20), 0);
		assert_eq!(at(&c, 8, 20), 255);
		c.fill_circle([20.0, 20.0], 5.0, paint("rgba(0, 0, 0, 0.5)"));
		assert_eq!(at(&c, 20, 20), 128);
	}

	#[test]
	fn a_text_halo_covers_a_band_round_the_outline() {
		let mut c = Canvas::new(40, 20, "#ffffff");
		c.band(&[([10.0, 10.0], [30.0, 10.0])], 1.5, paint("#000000"));
		let at = |c: &Canvas, x: usize, y: usize| c.rgba[(y * 40 + x) * 4];
		// the rows whose centres lie within 1.5 of the side, and half of the next row out
		assert_eq!((at(&c, 20, 9), at(&c, 20, 10), at(&c, 20, 8), at(&c, 20, 11), at(&c, 20, 12)), (0, 0, 128, 128, 255));
		// round ends: (31.5, 10.5) is 1.58 from the end (30, 10)
		assert_eq!((at(&c, 30, 10), at(&c, 31, 10), at(&c, 32, 10)), (0, 148, 255));
	}

	#[test]
	fn a_half_pixel_line_shares_two_columns() {
		let mut c = Canvas::new(10, 10, "#ffffff");
		c.line([5.0, 0.0], [5.0, 10.0], 1.0, paint("#000000"), &[]);
		let at = |x: usize| c.rgba[(5 * 10 + x) * 4];
		assert_eq!((at(4), at(5), at(6)), (128, 128, 255));
	}
}
