//! The v4 render sheet (the live query `v4_render`): port of `src/motion-v4/render/editor-render.js` (59 lines) with
//! the parts of `src/studio-contact-sheet.js` it reads (boxDownscaleRgba, paintDots, tileRgba) and the label font
//! (cc-told font.rs, the port of `src/motion-v4/render/font.js`). One render per cell from the cell's own camera, the
//! cell's dots and label painted on, the tiles laid row-major into one bottom-up RGBA buffer. The page's glue
//! (`src/kernel/v4-sheet.js`) checks the request here, draws each cell through the page's renderFrameBuffer (the
//! kernel's capture) and hands the pixels to `sheet` (web.rs `v4_sheet`); the PNG is the page's encoder's.
//!
//! - `v4.sheetCheck` { args }: renderV4Sheet's checks of `{ tile: { width, height }, columns, cells }`, with its
//!   words; answers `{ rows }`.
use cc_doc::json::Value;
use cc_motion::math::{hypot, round};
use cc_told::font::{paint_label, Style};
use cc_told::pi::render::u8js;
use cc_told::studio::scene::jsx::ns;

pub const METHODS: [&str; 1] = ["v4.sheetCheck"];

const MAX_SIDE: f64 = 2576.0;
const MAX_CELLS: usize = 32;
const BLANK: u8 = 40;

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"v4.sheetCheck" => check(params.get("args").unwrap_or(&Value::Null)).map(|s| Value::obj(vec![("rows", Value::Num(s.rows as f64))])),
		_ => Err(format!("unknown method {method}")),
	}
}

/// `Number.isInteger(v)`.
fn integer(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_f64).filter(|n| n.is_finite() && n.fract() == 0.0)
}

/// `v` as a relational comparison reads it (ToNumber of a primitive; NaN for an object).
fn as_number(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(Value::Num(n)) => *n,
		Some(Value::Str(s)) => {
			let t = s.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse::<f64>().unwrap_or(f64::NAN)
			}
		}
		Some(_) => f64::NAN,
	}
}

/// `finite(v, n)`: a list of n finite numbers.
fn finite(v: Option<&Value>, n: usize) -> bool {
	v.and_then(Value::as_arr).is_some_and(|a| a.len() == n && a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite)))
}

/// `checkCell(cell, i)`.
fn check_cell(cell: &Value, i: usize) -> Result<(), String> {
	if cell.is_null() {
		return Ok(());
	}
	let bad = |what: &str| Err(format!("v4_render cells[{i}]: {what}."));
	if !integer(cell.get("frame")).is_some_and(|f| f >= 0.0) {
		return bad("frame must be an integer >= 0");
	}
	if !finite(cell.get("eye"), 3) {
		return bad("eye must be 3 numbers");
	}
	if !finite(cell.get("quaternion"), 4) {
		return bad("quaternion must be 4 numbers");
	}
	let fov = as_number(cell.get("fovDeg"));
	if !(fov > 0.0 && fov < 180.0) {
		return bad("fovDeg must be between 0 and 180");
	}
	if let Some(fade) = cell.get("fade") {
		if !fade.as_arr().is_some_and(|a| a.iter().all(|id| id.as_str().is_some())) {
			return bad("fade must be a list of record ids");
		}
	}
	if let Some(dots) = cell.get("dots") {
		if dots.as_arr().is_none() {
			return bad("dots must be a list");
		}
	}
	Ok(())
}

/// A checked sheet request: the tile size, the grid and the cells.
pub struct Plan<'a> {
	pub width: usize,
	pub height: usize,
	pub columns: usize,
	pub rows: usize,
	pub cells: &'a [Value],
}

/// renderV4Sheet's checks, in its order and with its words.
pub fn check(args: &Value) -> Result<Plan<'_>, String> {
	let tile = args.get("tile");
	let tw = integer(tile.and_then(|t| t.get("width")));
	let th = integer(tile.and_then(|t| t.get("height")));
	let (Some(tw), Some(th)) = (tw.filter(|w| *w >= 1.0), th.filter(|h| *h >= 1.0)) else {
		return Err("v4_render: tile needs an integer width and height.".into());
	};
	let Some(columns) = integer(args.get("columns")).filter(|c| *c >= 1.0) else {
		return Err("v4_render: columns must be an integer >= 1.".into());
	};
	let cells = match args.get("cells").and_then(Value::as_arr) {
		Some(c) if !c.is_empty() => c,
		_ => return Err("v4_render: cells must be a non-empty list.".into()),
	};
	if cells.len() > MAX_CELLS {
		return Err(format!("v4_render: at most {MAX_CELLS} cells a sheet; got {}.", cells.len()));
	}
	let rows = (cells.len() as f64 / columns).ceil();
	if tw * columns > MAX_SIDE || th * rows > MAX_SIDE {
		return Err(format!("v4_render: a {}x{} sheet passes {} px on a side.", ns(tw * columns), ns(th * rows), ns(MAX_SIDE)));
	}
	for (i, cell) in cells.iter().enumerate() {
		check_cell(cell, i)?;
	}
	Ok(Plan { width: tw as usize, height: th as usize, columns: columns as usize, rows: rows as usize, cells })
}

/// studio-contact-sheet.js `boxDownscaleRgba(data, width, height, outWidth, outHeight)`: each output pixel is the mean
/// of the source pixels it covers.
pub fn box_downscale_rgba(data: &[u8], width: usize, height: usize, out_width: usize, out_height: usize) -> Vec<u8> {
	let mut out = vec![0u8; out_width * out_height * 4];
	for y in 0..out_height {
		let y0 = y * height / out_height;
		let y1 = (y0 + 1).max((y + 1) * height / out_height);
		for x in 0..out_width {
			let x0 = x * width / out_width;
			let x1 = (x0 + 1).max((x + 1) * width / out_width);
			let mut sum = [0f64; 4];
			for sy in y0..y1 {
				for sx in x0..x1 {
					let i = (sy * width + sx) * 4;
					for (k, s) in sum.iter_mut().enumerate() {
						// a typed array read past its end is undefined: NaN in the sum, 0 when stored
						*s += data.get(i + k).map_or(f64::NAN, |v| *v as f64);
					}
				}
			}
			let n = ((y1 - y0) * (x1 - x0)) as f64;
			let o = (y * out_width + x) * 4;
			for k in 0..4 {
				out[o + k] = u8js(round(sum[k] / n));
			}
		}
	}
	out
}

/// studio-contact-sheet.js `paintDots(data, width, height, dots)` on a bottom-up RGBA buffer: { x, y (from the bottom
/// row), r, color [r, g, b], alpha 0..1, ring } with ring drawing a 1 px white circle around the dot at r + 2.
pub fn paint_dots(data: &mut [u8], width: usize, height: usize, dots: &[Value]) -> Result<(), String> {
	let (w, h) = (width as i64, height as i64);
	let mut put = |x: i64, y: i64, rgb: [f64; 3], a: f64| {
		if x < 0 || y < 0 || x >= w || y >= h {
			return;
		}
		let i = ((y * w + x) * 4) as usize;
		for k in 0..3 {
			let d = data[i + k] as f64;
			data[i + k] = u8js(round(d + (rgb[k] - d) * a));
		}
	};
	for dot in dots {
		let n = |k: &str| as_number(dot.get(k));
		let color = dot.get("color").and_then(Value::as_arr).ok_or("v4_render: a dot needs a color [r, g, b]")?;
		let rgb = [0, 1, 2].map(|k| as_number(color.get(k)));
		let alpha = match dot.get("alpha") {
			None => 1.0,
			a => as_number(a),
		};
		let ring = cc_motion::v3::val::truthy(dot.get("ring"));
		let r = n("r");
		let (cx, cy) = (round(n("x")), round(n("y")));
		let reach = r.ceil() + if ring { 3.0 } else { 0.0 };
		if !(cx.is_finite() && cy.is_finite() && reach.is_finite()) {
			continue; // the JS loop runs no step for a NaN bound
		}
		let (cx, cy, reach) = (cx as i64, cy as i64, reach as i64);
		for dy in -reach..=reach {
			for dx in -reach..=reach {
				let d = hypot(&[dx as f64, dy as f64]);
				if d <= r {
					put(cx + dx, cy + dy, rgb, alpha);
				} else if ring && (d - r - 2.0).abs() <= 0.5 {
					put(cx + dx, cy + dy, [255.0, 255.0, 255.0], 1.0);
				}
			}
		}
	}
	Ok(())
}

/// studio-contact-sheet.js `tileRgba(tiles, tileWidth, tileHeight, { columns, rows, bottomUp })`: equal tiles
/// row-major into one buffer; empty cells stay opaque black. With bottom_up the first row of tiles is the last block of
/// rows.
pub fn tile_rgba(tiles: &[Vec<u8>], tile_width: usize, tile_height: usize, columns: usize, rows: usize, bottom_up: bool) -> (Vec<u8>, usize, usize) {
	let (width, height) = (tile_width * columns, tile_height * rows);
	let mut data = vec![0u8; width * height * 4];
	for px in data.chunks_mut(4) {
		px[3] = 255;
	}
	for (index, tile) in tiles.iter().enumerate() {
		let (column, row) = (index % columns, index / columns);
		let top = (if bottom_up { rows - 1 - row } else { row }) * tile_height;
		for y in 0..tile_height {
			let from = &tile[y * tile_width * 4..(y + 1) * tile_width * 4];
			let at = ((top + y) * width + column * tile_width) * 4;
			data[at..at + from.len()].copy_from_slice(from);
		}
	}
	(data, width, height)
}

/// `String(cell.label)` of a label a cell carries, or None where `if (cell.label)` skips it.
fn label_text(v: Option<&Value>) -> Option<String> {
	let v = v.filter(|l| cc_motion::v3::val::truthy(Some(l)))?;
	Some(match v {
		Value::Str(s) => s.clone(),
		Value::Num(n) => ns(*n),
		Value::Bool(b) => b.to_string(),
		other => other.to_json(),
	})
}

/// One shot of a cell as the renderer answered it: its size and RGBA rows, bottom first.
pub struct Shot<'a> {
	pub width: usize,
	pub height: usize,
	pub data: &'a [u8],
}

/// renderV4Sheet after the renders: each cell's tile (a blank for a null cell; the shot at the tile size, else box
/// filtered to it), its dots and its label painted on, tiled bottom-up. `shots` holds one shot per non-null cell, in
/// order. Answers the sheet's RGBA rows (bottom first), width and height.
pub fn sheet(plan: &Plan, shots: &[Shot]) -> Result<(Vec<u8>, usize, usize), String> {
	let (tw, th) = (plan.width, plan.height);
	let mut tiles = Vec::with_capacity(plan.cells.len());
	let mut next = shots.iter();
	for cell in plan.cells {
		if cell.is_null() {
			let mut blank = vec![BLANK; tw * th * 4];
			for px in blank.chunks_mut(4) {
				px[3] = 255;
			}
			tiles.push(blank);
			continue;
		}
		let shot = next.next().ok_or("v4_render: a cell has no shot")?;
		let mut data = if shot.width == tw && shot.height == th { shot.data.to_vec() } else { box_downscale_rgba(shot.data, shot.width, shot.height, tw, th) };
		data.resize(tw * th * 4, 0);
		if let Some(dots) = cell.get("dots").and_then(Value::as_arr).filter(|d| !d.is_empty()) {
			paint_dots(&mut data, tw, th, dots)?;
		}
		if let Some(text) = label_text(cell.get("label")) {
			let length = text.encode_utf16().count();
			let scale = if tw >= 300 && length * 12 + 4 <= tw { 2 } else { 1 };
			paint_label(&mut data, tw, th, 0, 0, &text, &Style { scale, bottom_up: true, ..Style::default() });
		}
		tiles.push(data);
	}
	Ok(tile_rgba(&tiles, tw, th, plan.columns, plan.rows, true))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}
	const CELL: &str = r#"{"frame":0,"eye":[0,1,2],"quaternion":[0,0,0,1],"fovDeg":30}"#;

	// The words are editor-render.js's own.
	#[test]
	fn checks_in_the_js_order_with_its_words() {
		let err = |s: &str| check(&v(s)).err().unwrap();
		assert_eq!(err(r#"{"tile":{"width":1.5,"height":2},"columns":1,"cells":[null]}"#), "v4_render: tile needs an integer width and height.");
		assert_eq!(err(r#"{"tile":{"width":2,"height":2},"columns":0,"cells":[null]}"#), "v4_render: columns must be an integer >= 1.");
		assert_eq!(err(r#"{"tile":{"width":2,"height":2},"columns":1,"cells":[]}"#), "v4_render: cells must be a non-empty list.");
		let many = format!(r#"{{"tile":{{"width":2,"height":2}},"columns":1,"cells":[{}]}}"#, vec!["null"; 33].join(","));
		assert_eq!(err(&many), "v4_render: at most 32 cells a sheet; got 33.");
		assert_eq!(err(r#"{"tile":{"width":1300,"height":2},"columns":2,"cells":[null]}"#), "v4_render: a 2600x2 sheet passes 2576 px on a side.");
		assert_eq!(err(r#"{"tile":{"width":2,"height":2},"columns":2,"cells":[null,{"frame":-1}]}"#), "v4_render cells[1]: frame must be an integer >= 0.");
		assert_eq!(err(r#"{"tile":{"width":2,"height":2},"columns":2,"cells":[{"frame":0,"eye":[0,1],"quaternion":[0,0,0,1],"fovDeg":30}]}"#), "v4_render cells[0]: eye must be 3 numbers.");
		assert_eq!(err(r#"{"tile":{"width":2,"height":2},"columns":2,"cells":[{"frame":0,"eye":[0,1,2],"quaternion":[0,0,0,1],"fovDeg":180}]}"#), "v4_render cells[0]: fovDeg must be between 0 and 180.");
		assert_eq!(err(r#"{"tile":{"width":2,"height":2},"columns":2,"cells":[{"frame":0,"eye":[0,1,2],"quaternion":[0,0,0,1],"fovDeg":30,"fade":[1]}]}"#), "v4_render cells[0]: fade must be a list of record ids.");
		assert_eq!(err(r#"{"tile":{"width":2,"height":2},"columns":2,"cells":[{"frame":0,"eye":[0,1,2],"quaternion":[0,0,0,1],"fovDeg":30,"dots":{}}]}"#), "v4_render cells[0]: dots must be a list.");
		// a fovDeg given as text compares as its number, as the JS's > and < read it
		let text_fov = v(r#"{"tile":{"width":2,"height":2},"columns":2,"cells":[{"frame":0,"eye":[0,1,2],"quaternion":[0,0,0,1],"fovDeg":"30"},null,null]}"#);
		let ok = check(&text_fov).unwrap();
		assert_eq!((ok.columns, ok.rows), (2, 2));
	}

	// Expected values from studio-contact-sheet.js run once in Node.
	#[test]
	fn downscale_dots_and_tiles() {
		// 4 x 2 -> 2 x 1: each output pixel the mean of a 2 x 2 block
		let data: Vec<u8> = (0..32).map(|i| (i * 7 % 256) as u8).collect();
		assert_eq!(box_downscale_rgba(&data, 4, 2, 2, 1), vec![70, 77, 84, 91, 126, 133, 140, 147]);
		// a dot of radius 1 at (1, 1) on a 3 x 3 black buffer, half alpha: the plus shape
		let mut buf = vec![0u8; 3 * 3 * 4];
		paint_dots(&mut buf, 3, 3, &[v(r#"{"x":1,"y":1,"r":1,"color":[255,0,100],"alpha":0.5}"#)]).unwrap();
		let at = |x: usize, y: usize| [buf[(y * 3 + x) * 4], buf[(y * 3 + x) * 4 + 2]];
		assert_eq!((at(1, 1), at(0, 1), at(0, 0)), ([128, 50], [128, 50], [0, 0]));
		// two 1 x 1 tiles in a 2 x 2 grid bottom-up: the first row of tiles is the last row of the buffer
		let (out, w, h) = tile_rgba(&[vec![1, 2, 3, 4], vec![5, 6, 7, 8]], 1, 1, 2, 2, true);
		assert_eq!((w, h), (2, 2));
		assert_eq!(out, vec![0, 0, 0, 255, 0, 0, 0, 255, 1, 2, 3, 4, 5, 6, 7, 8]);
	}

	#[test]
	fn a_sheet_of_a_shot_and_a_blank() {
		let args = v(&format!(r#"{{"tile":{{"width":2,"height":1}},"columns":2,"cells":[{CELL},null]}}"#));
		let plan = check(&args).unwrap();
		let px = [9u8, 9, 9, 255, 9, 9, 9, 255];
		let (out, w, h) = sheet(&plan, &[Shot { width: 2, height: 1, data: &px }]).unwrap();
		assert_eq!((w, h), (4, 1));
		assert_eq!(out, vec![9, 9, 9, 255, 9, 9, 9, 255, 40, 40, 40, 255, 40, 40, 40, 255]);
		// a label paints the strip from the top-left corner
		let labelled = v(&format!(r#"{{"tile":{{"width":8,"height":12}},"columns":1,"cells":[{}]}}"#, CELL.replace("}", r#","label":"a"}"#)));
		let plan = check(&labelled).unwrap();
		let shot = vec![0u8; 8 * 12 * 4];
		let (out, _, _) = sheet(&plan, &[Shot { width: 8, height: 12, data: &shot }]).unwrap();
		// the top row of the picture is the last buffer row: its first pixel is the strip's grey
		assert_eq!(&out[11 * 8 * 4..11 * 8 * 4 + 4], &[12, 12, 12, 255]);
	}
}
