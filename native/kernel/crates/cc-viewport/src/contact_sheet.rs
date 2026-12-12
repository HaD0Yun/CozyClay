//! verify_result's contact sheet and closeup sheet: port of `src/studio-contact-sheet.js` (which frames of a range a
//! sheet shows, its grid, how each render shrinks and where it lands) and of the pixel part of `src/studio-closeup.js`
//! (the panes laid side by side, turned to rows top first, the dividers between them). The box filter, the dots and
//! the tiling are v4_sheet.rs's (ported there from the same file). The page's glue is `src/studio-contact-sheet.js`
//! (same export names, each a call of this module); the closeup's labels are canvas text in the browser's font and stay
//! in `src/studio-closeup.js`.
//!
//! - `sheet.frames` { range, frameCount, count? }: sampleContactSheetFrames; a frame that is not finite is null.
//! - `sheet.grid` { frameCount, viewCount? }: sheetGrid, `{ columns, rows, layout }`.
//! - `sheet.tileSide` { grid: { columns, rows }, maxSide? }: viewTileSide.
use crate::v4_sheet::{box_downscale_rgba, tile_rgba};
use cc_doc::json::{fmt_number, Value};
use cc_motion::math::round;

pub const METHODS: [&str; 3] = ["sheet.frames", "sheet.grid", "sheet.tileSide"];

const COLUMNS: usize = 3;
const ROWS: usize = 2;
pub const LAYOUT: &str = "3x2 row-major";
pub const MAX_SIDE: f64 = 1600.0;
const VIEW_MAX_HEIGHT: f64 = 900.0;
/// studio-closeup.js: the 2 px divider drawn left of every pane but the first (`#16181d`).
const DIVIDER: [u8; 4] = [0x16, 0x18, 0x1d, 255];

fn num(v: Option<&Value>) -> f64 {
	match v {
		Some(Value::Num(n)) => *n,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		_ => f64::NAN,
	}
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"sheet.frames" => {
			let count = match params.get("count") {
				None | Some(Value::Null) => (COLUMNS * ROWS) as f64,
				c => num(c),
			};
			let frames = sample_frames(params.get("range").unwrap_or(&Value::Null), num(params.get("frameCount")), count);
			Ok(Value::Arr(frames.into_iter().map(|f| if f.is_finite() { Value::Num(f) } else { Value::Null }).collect()))
		}
		"sheet.grid" => {
			let views = match params.get("viewCount") {
				None | Some(Value::Null) => 0.0,
				v => num(v),
			};
			let (columns, rows, layout) = sheet_grid(num(params.get("frameCount")), views);
			Ok(Value::obj(vec![("columns", Value::Num(columns)), ("rows", Value::Num(rows)), ("layout", Value::str(layout))]))
		}
		"sheet.tileSide" => {
			let grid = params.get("grid").unwrap_or(&Value::Null);
			let max_side = match params.get("maxSide") {
				None | Some(Value::Null) => MAX_SIDE,
				m => num(m),
			};
			Ok(Value::Num(view_tile_side(num(grid.get("columns")), num(grid.get("rows")), max_side)))
		}
		_ => Err(format!("unknown method {method}")),
	}
}

/// `Array.from({ length })`'s length (ToLength): NaN and negatives are 0, a fraction is cut.
fn to_length(n: f64) -> usize {
	if n.is_nan() || n <= 0.0 {
		0
	} else {
		n.floor().min(1e9) as usize
	}
}

/// sampleContactSheetFrames(range, frameCount, count): up to `count` frames spread evenly over a half-open range,
/// first and last included; "whole_clip" (or no range) is frames 0..frameCount-1.
pub fn sample_frames(range: &Value, frame_count: f64, count: f64) -> Vec<f64> {
	let whole = match range {
		Value::Null | Value::Bool(false) => true,
		Value::Str(s) => s.is_empty() || s == "whole_clip",
		Value::Num(n) => *n == 0.0 || n.is_nan(),
		_ => false,
	};
	let (start, end) = if whole { (0.0, frame_count) } else { (num(range.get("startFrame")), num(range.get("endFrameExclusive"))) };
	let length = end - start;
	if length <= count {
		return (0..to_length(length)).map(|i| start + i as f64).collect();
	}
	(0..to_length(count)).map(|i| start + round((i as f64 * (length - 1.0)) / (count - 1.0))).collect()
}

/// sheetGrid(frameCount, viewCount): 3x2 row-major for up to 6 frames, 4x2 for 7-8; views of its own (viewCount >= 1)
/// take a column per frame and a row per view when there are several views or at most 3 frames.
pub fn sheet_grid(frame_count: f64, view_count: f64) -> (f64, f64, String) {
	if view_count > 1.0 || (view_count == 1.0 && frame_count <= 3.0) {
		return (frame_count, view_count, format!("{}x{} row-major, a row per view", fmt_number(frame_count), fmt_number(view_count)));
	}
	if frame_count <= (COLUMNS * ROWS) as f64 {
		(COLUMNS as f64, ROWS as f64, LAYOUT.to_string())
	} else {
		(4.0, 2.0, "4x2 row-major".to_string())
	}
}

/// viewTileSide({ columns, rows }, maxSide): the square tile side that keeps the sheet within maxSide wide and 900 high.
pub fn view_tile_side(columns: f64, rows: f64, max_side: f64) -> f64 {
	1f64.max((max_side / columns).min(VIEW_MAX_HEIGHT / rows).floor())
}

/// One render as the page read it back: its size and RGBA rows, bottom first.
pub struct Shot<'a> {
	pub width: usize,
	pub height: usize,
	pub data: &'a [u8],
}

/// Both render paths round the cell size down before computing the total sheet dimensions.
pub(crate) fn tile_size(width: usize, height: usize, max_side: f64, columns: usize, rows: usize) -> (usize, usize) {
	let scale = 1f64.min(max_side / ((width * columns) as f64).max((height * rows) as f64));
	(1f64.max((width as f64 * scale).floor()) as usize, 1f64.max((height as f64 * scale).floor()) as usize)
}

/// buildContactSheet after the renders: the tile size from the first shot (the whole sheet's longest side at most
/// `max_side`), every shot box-filtered to it, tiled row-major into one bottom-up buffer. No shot: an empty 0x0 sheet.
pub fn build(shots: &[Shot], max_side: f64, columns: usize, rows: usize) -> (Vec<u8>, usize, usize) {
	let Some(first) = shots.first() else { return (Vec::new(), 0, 0) };
	let (tw, th) = tile_size(first.width, first.height, max_side, columns, rows);
	let tiles: Vec<Vec<u8>> = shots.iter().map(|s| box_downscale_rgba(s.data, s.width, s.height, tw, th)).collect();
	tile_rgba(&tiles, tw, th, columns, rows, true)
}

/// The closeup's panes (each RGBA rows bottom first, `pane_width` x `pane_height`) side by side, as rows top first,
/// with the 2 px divider at the left edge of every pane but the first.
pub fn closeup(panes: &[Vec<u8>], pane_width: usize, pane_height: usize) -> (Vec<u8>, usize, usize) {
	let (bottom_up, width, height) = tile_rgba(panes, pane_width, pane_height, panes.len().max(1), 1, true);
	let row = width * 4;
	let mut out = vec![0u8; bottom_up.len()];
	for y in 0..height {
		out[y * row..(y + 1) * row].copy_from_slice(&bottom_up[(height - 1 - y) * row..(height - y) * row]);
	}
	for i in 1..panes.len() {
		let x = i * pane_width;
		for y in 0..height {
			for px in [x - 1, x] {
				if px < width {
					out[(y * width + px) * 4..(y * width + px) * 4 + 4].copy_from_slice(&DIVIDER);
				}
			}
		}
	}
	(out, width, height)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}

	#[test]
	fn samples_as_the_js() {
		let whole = sample_frames(&v("\"whole_clip\""), 240.0, 6.0);
		assert_eq!(whole, vec![0.0, 48.0, 96.0, 143.0, 191.0, 239.0]);
		assert_eq!(sample_frames(&Value::Null, 240.0, 6.0), whole);
		assert_eq!(sample_frames(&v("{\"startFrame\":24,\"endFrameExclusive\":72}"), 240.0, 6.0), vec![24.0, 33.0, 43.0, 52.0, 62.0, 71.0]);
		assert_eq!(sample_frames(&v("{\"startFrame\":10,\"endFrameExclusive\":14}"), 240.0, 6.0), vec![10.0, 11.0, 12.0, 13.0]);
		assert!(sample_frames(&v("{\"startFrame\":10,\"endFrameExclusive\":4}"), 240.0, 6.0).is_empty());
		assert_eq!(sample_frames(&v("{\"startFrame\":0,\"endFrameExclusive\":40}"), 40.0, 3.0), vec![0.0, 20.0, 39.0]);
	}

	#[test]
	fn grids_and_sides() {
		let g = |f: f64, w: f64| {
			let (c, r, _) = sheet_grid(f, w);
			(c, r)
		};
		assert_eq!((g(6.0, 0.0), g(2.0, 0.0), g(8.0, 0.0)), ((3.0, 2.0), (3.0, 2.0), (4.0, 2.0)));
		assert_eq!((g(6.0, 1.0), g(8.0, 1.0), g(3.0, 1.0), g(6.0, 2.0)), ((3.0, 2.0), (4.0, 2.0), (3.0, 1.0), (6.0, 2.0)));
		assert_eq!(sheet_grid(6.0, 2.0).2, "6x2 row-major, a row per view");
		assert_eq!(sheet_grid(7.0, 0.0).2, "4x2 row-major");
		let sizes: Vec<(f64, f64)> = [(6.0, 1.0), (8.0, 1.0), (3.0, 1.0), (1.0, 1.0), (6.0, 2.0), (8.0, 2.0), (1.0, 2.0)]
			.iter()
			.map(|&(f, w)| {
				let (c, r) = g(f, w);
				let s = view_tile_side(c, r, MAX_SIDE);
				(c * s, r * s)
			})
			.collect();
		assert_eq!(sizes, vec![(1350.0, 900.0), (1600.0, 800.0), (1599.0, 533.0), (900.0, 900.0), (1596.0, 532.0), (1600.0, 400.0), (450.0, 900.0)]);
	}

	#[test]
	fn builds_a_sheet_from_shots() {
		let (w, h) = (2400usize, 100usize);
		let frames = [0u8, 48, 96, 143, 191, 239];
		let bufs: Vec<Vec<u8>> = frames.iter().map(|&f| vec![f; w * h * 4]).collect();
		let shots: Vec<Shot> = bufs.iter().map(|b| Shot { width: w, height: h, data: b }).collect();
		let (data, sw, sh) = build(&shots, MAX_SIDE, 3, 2);
		assert_eq!((sw, sh), (1599, 44));
		let (tw, th) = (sw / 3, sh / 2);
		let at = |c: usize, r: usize| data[(((1 - r) * th) * sw + c * tw) * 4];
		assert_eq!([at(0, 0), at(1, 0), at(2, 0), at(0, 1), at(1, 1), at(2, 1)], frames);
		assert_eq!(build(&[], MAX_SIDE, 3, 2), (Vec::new(), 0, 0));
	}

	#[test]
	fn closeup_turns_rows_and_draws_dividers() {
		// two 3x2 panes; pane 0 rows bottom first are [1, 2], pane 1 [3, 4]
		let pane = |a: u8, b: u8| [vec![a; 3 * 4], vec![b; 3 * 4]].concat();
		let (out, w, h) = closeup(&[pane(1, 2), pane(3, 4)], 3, 2);
		assert_eq!((w, h), (6, 2));
		let px = |x: usize, y: usize| out[(y * w + x) * 4];
		// top row first: pane 0's last row (2), pane 1's (4); columns 2 and 3 are the divider
		assert_eq!([px(0, 0), px(1, 0), px(2, 0), px(3, 0), px(4, 0), px(5, 0)], [2, 2, 0x16, 0x16, 4, 4]);
		assert_eq!([px(0, 1), px(5, 1)], [1, 3]);
	}
}
